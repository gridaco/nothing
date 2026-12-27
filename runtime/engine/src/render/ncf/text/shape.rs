//! Turns a paragraph into lines of glyphs: shaping, the faces that stand in
//! where a font has no glyph, and line breaks.
use super::paragraph::{Paragraph, compatible};
use crate::render::{
    face::language,
    ncf::{fonts::ResolvedFace, moment::Moment},
};
use icu_segmenter::LineSegmenter;
use rustybuzz::{BufferFlags, Direction, GlyphBuffer, UnicodeBuffer, ttf_parser::GlyphId};
use std::{cell::RefCell, collections::HashMap, ops::Range, sync::Arc};
use unicode_bidi::{Level, ParagraphBidiInfo};
use unicode_script::{Script, UnicodeScript};
use unicode_segmentation::UnicodeSegmentation;

/// The letters between two hard breaks. To find out where their lines end, they
/// are set up to one place after another. What is the same each time stays here.
struct Passage<'p> {
    /// Where it begins in the text.
    base: usize,
    /// One for each byte.
    scripts: Vec<Script>,
    bidi: ParagraphBidiInfo<'p>,
    /// Whether it has letters that join with others.
    joins: bool,
    /// Which font has a letter that the font of its run lacks, if there is one.
    stand_ins: RefCell<HashMap<Lacked<'p>, Option<Arc<ResolvedFace>>>>,
}

/// All that decides which font stands in for a letter: the run that it belongs
/// to, how it's set, the letter, and what the shaper sees around it.
type Lacked<'p> = (usize, Shaper, &'p str, [&'p str; 2]);

impl<'p> Passage<'p> {
    fn new(text: &'p str, base: usize, level: Level) -> Self {
        let scripts = paragraph_scripts(text);
        Self {
            base,
            joins: scripts.iter().any(|&script| joins(script)),
            scripts,
            bidi: ParagraphBidiInfo::new(text, Some(level)),
            stand_ins: RefCell::default(),
        }
    }
}

impl Paragraph<'_, '_> {
    fn shape<'p>(&'p self, ctx: &Moment<'_>, passage: &Passage<'p>, range: Range<usize>) -> Line {
        let Passage {
            base,
            scripts,
            bidi,
            ..
        } = passage;
        let mut line = Line {
            next: range.end,
            ..Line::default()
        };
        if range.is_empty() {
            return line;
        }
        let adjusted;
        let levels = if bidi.has_rtl() {
            adjusted = bidi.reordered_levels(range.start - base..range.end - base);
            &adjusted
        } else {
            &bidi.levels
        };
        let mut groups: Vec<(Range<usize>, Script, Level)> = Vec::new();
        for (offset, cluster) in self.copy[range.clone()].grapheme_indices(true) {
            let start = range.start + offset;
            let end = start + cluster.len();
            let script = scripts[start - base];
            let level = levels[start - base];
            if let Some((range, previous_script, previous_level)) = groups.last_mut()
                && *previous_script == script
                && *previous_level == level
                && compatible(
                    &self.runs[self.run_at(range.start)].style,
                    &self.runs[self.run_at(start)].style,
                )
            {
                range.end = end;
            } else {
                groups.push((start..end, script, level));
            }
        }
        let group_levels: Vec<_> = groups.iter().map(|(_, _, level)| *level).collect();
        for index in ParagraphBidiInfo::reorder_visual(&group_levels) {
            let (group, script, level) = &groups[index];
            let pre = &self.copy[range.start..group.start];
            let post = &self.copy[group.end..range.end];
            let shaper = Shaper {
                script: *script,
                rtl: level.is_rtl(),
            };
            self.shape_group(ctx, passage, &mut line, group.clone(), shaper, pre, post);
        }
        line
    }

    fn shape_group<'p>(
        &'p self,
        ctx: &Moment<'_>,
        passage: &Passage<'p>,
        line: &mut Line,
        range: Range<usize>,
        shaper: Shaper,
        pre: &str,
        post: &str,
    ) {
        let rtl = shaper.rtl;
        let style = &self.runs[self.run_at(range.start)].style;
        let copy = &self.copy[range.clone()];
        let primary = shaper.shape(&style.face, copy, pre, post);
        let clusters = glyph_ranges(&primary, copy.len());
        let mut missing: Vec<_> = (clusters.iter().cloned())
            .filter_map(|(range, indices)| {
                primary.glyph_infos()[indices]
                    .iter()
                    .any(|glyph| glyph.glyph_id == 0)
                    .then_some(range)
            })
            .collect();
        if missing.is_empty() {
            line.append(
                &style.face,
                style.size,
                range.start,
                copy.len(),
                &primary,
                rtl,
            );
            return;
        }

        let first = line.glyphs.len();
        // Where the line ends can decide which font has a letter that joins.
        line.requires_wrap_search |= passage.joins;
        missing.sort_unstable_by_key(|range| range.start);
        let mut pieces: Vec<(Range<usize>, Option<Arc<ResolvedFace>>)> = Vec::new();
        let mut starts = Vec::new();
        for (start, cluster) in copy.grapheme_indices(true) {
            starts.push(start);
            let end = start + cluster.len();
            let affected = missing
                .get(missing.partition_point(|range| range.end <= start))
                .is_some_and(|range| range.start < end);
            let face = if affected {
                let run = self.run_at(range.start + start);
                let request = &self.runs[run].style;
                let before = &self.copy[range.start - pre.len()..range.start + start];
                let after = &self.copy[range.start + end..range.end + post.len()];
                let lacked = (run, shaper, cluster, shaper.around(before, after));
                let known = passage.stand_ins.borrow().get(&lacked).cloned();
                known.unwrap_or_else(|| {
                    let covers = |candidate: &ResolvedFace| {
                        shaper
                            .shape(candidate, cluster, before, after)
                            .glyph_infos()
                            .iter()
                            .all(|glyph| glyph.glyph_id != 0)
                    };
                    let (family, weight) = (&request.family, request.weight);
                    let face = ctx.fonts.fallback(family, weight, cluster, covers);
                    let mut stand_ins = passage.stand_ins.borrow_mut();
                    stand_ins.insert(lacked, face.clone());
                    face
                })
            } else {
                Some(Arc::clone(&style.face))
            };
            if let Some((prev, previous_face)) = pieces.last_mut()
                && let (Some(face), Some(previous_face)) = (&face, previous_face)
                && Arc::ptr_eq(face, previous_face)
            {
                prev.end = end;
            } else {
                pieces.push((start..end, face));
            }
        }

        if rtl {
            pieces.reverse();
        }
        for (part, face) in pieces {
            let absolute = range.start + part.start..range.start + part.end;
            if let Some(face) = face {
                let before = &self.copy[range.start - pre.len()..absolute.start];
                let after = &self.copy[absolute.end..range.end + post.len()];
                let shaped = shaper.shape(&face, &copy[part.clone()], before, after);
                let ranges = glyph_ranges(&shaped, part.len());
                if !ranges.iter().any(|(_, indices)| {
                    shaped.glyph_infos()[indices.clone()]
                        .iter()
                        .any(|glyph| glyph.glyph_id == 0)
                }) {
                    line.append(&face, style.size, absolute.start, part.len(), &shaped, rtl);
                } else {
                    // A fallback face may change contextual substitutions at a run boundary.
                    // Resolve that piece at the grapheme boundaries already tested above.
                    // A shorter piece may not need that, and be wider than this.
                    line.requires_wrap_search = true;
                    let mut clusters: Vec<_> = copy[part.clone()].grapheme_indices(true).collect();
                    if rtl {
                        clusters.reverse();
                    }
                    for (start, cluster) in clusters {
                        let start = absolute.start + start;
                        let end = start + cluster.len();
                        let before = &self.copy[range.start - pre.len()..start];
                        let after = &self.copy[end..range.end + post.len()];
                        let shaped = shaper.shape(&face, cluster, before, after);
                        if shaped.glyph_infos().iter().any(|glyph| glyph.glyph_id == 0) {
                            line.missing(&style.face, style.size, start..end, rtl);
                        } else {
                            line.append(&face, style.size, start, cluster.len(), &shaped, rtl);
                        }
                    }
                }
            } else {
                line.missing(&style.face, style.size, absolute, rtl);
            }
        }
        // The font of the run also has to lack the same letters after a cut. And a
        // letter gets one font with all its marks, so a cut between them can bring
        // another one.
        let mut safe = vec![false; copy.len()];
        for (cluster, indices) in clusters {
            safe[cluster.start] = starts.binary_search(&cluster.start).is_ok()
                && !primary.glyph_infos()[indices.start].unsafe_to_break();
        }
        for glyph in &mut line.glyphs[first..] {
            glyph.safe_break &= safe[glyph.cluster.start - range.start];
        }
    }

    pub(super) fn lines(
        &self,
        ctx: &Moment<'_>,
        max_width: Option<f64>,
        level: Level,
    ) -> Vec<Line> {
        let mut lines = Vec::new();
        let segmenter = LineSegmenter::new_dictionary(Default::default());
        let mut base = 0;
        let breaks = self
            .copy
            .grapheme_indices(true)
            .filter(|&(_, cluster)| cluster.chars().all(is_hard_break));
        let paragraphs = breaks
            .map(|(byte, cluster)| (byte, cluster.len()))
            .chain(std::iter::once((self.copy.len(), 0)));
        for (paragraph_end, separator_len) in paragraphs {
            let hard = &self.copy[base..paragraph_end];
            let passage = Passage::new(hard, base, level);
            let whole = self.shape(ctx, &passage, base..paragraph_end);
            if let Some(limit) = max_width.filter(|&w| whole.width > w) {
                let breaks: Vec<_> = segmenter
                    .segment_str(hard)
                    .filter(|&n| n > 0)
                    .map(|n| {
                        let measured = if n == hard.len() {
                            n
                        } else {
                            hard[..n].trim_end_matches(' ').len()
                        };
                        (base + measured, base + n)
                    })
                    .collect();
                // The unbroken measurement only licenses early-out where every
                // candidate boundary preserves shaping and advances are nonnegative.
                let monotone = !passage.bidi.has_rtl()
                    && !whole.requires_wrap_search
                    && breaks.iter().all(|&(end, next)| {
                        whole.safe_cut(end, paragraph_end) && whole.safe_cut(next, paragraph_end)
                    });
                let mut first = 0;
                while first < breaks.len() {
                    let mut last = first;
                    let mut line = self.shape(ctx, &passage, base..breaks[first].0.max(base));
                    if line.width <= limit || !monotone {
                        for (candidate, &(end, _)) in breaks.iter().enumerate().skip(first + 1) {
                            let measured = self.shape(ctx, &passage, base..end.max(base));
                            if measured.width <= limit {
                                last = candidate;
                                line = measured;
                            } else if monotone {
                                break;
                            }
                        }
                    }
                    line.next = breaks[last].1;
                    base = line.next;
                    lines.push(line);
                    first = last + 1;
                }
            } else {
                lines.push(whole);
            }
            let line = lines
                .last_mut()
                .expect("a paragraph occupies at least one line");
            line.next = paragraph_end + separator_len;
            base = line.next;
        }
        lines
    }
}

pub(super) struct Glyph {
    pub(super) face: Arc<ResolvedFace>,
    pub(super) id: GlyphId,
    pub(super) missing: bool,
    pub(super) cluster: Range<usize>,
    safe_break: bool,
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) scale: f64,
    #[cfg(feature = "host-audio")]
    pub(super) advance_end: f64,
    #[cfg(feature = "host-audio")]
    pub(super) rtl: bool,
}

#[derive(Default)]
pub(super) struct Line {
    pub(super) next: usize,
    pub(super) width: f64,
    pub(super) glyphs: Vec<Glyph>,
    requires_wrap_search: bool,
}

impl Line {
    fn append(
        &mut self,
        face: &Arc<ResolvedFace>,
        size: f64,
        start: usize,
        len: usize,
        glyphs: &GlyphBuffer,
        _rtl: bool,
    ) {
        let scale = size / f64::from(face.face().units_per_em());
        for (cluster, indices) in glyph_ranges(glyphs, len) {
            let cluster = start + cluster.start..start + cluster.end;
            for i in indices {
                let info = glyphs.glyph_infos()[i];
                let pos = glyphs.glyph_positions()[i];
                let end = self.width + f64::from(pos.x_advance) * scale;
                self.glyphs.push(Glyph {
                    face: Arc::clone(face),
                    id: GlyphId(info.glyph_id as u16),
                    missing: false,
                    cluster: cluster.clone(),
                    safe_break: !info.unsafe_to_break(),
                    scale,
                    x: self.width + f64::from(pos.x_offset) * scale,
                    y: f64::from(pos.y_offset) * scale,
                    #[cfg(feature = "host-audio")]
                    advance_end: end,
                    #[cfg(feature = "host-audio")]
                    rtl: _rtl,
                });
                self.requires_wrap_search |= pos.x_advance < 0;
                self.width = end;
            }
        }
    }

    fn missing(&mut self, face: &Arc<ResolvedFace>, size: f64, cluster: Range<usize>, _rtl: bool) {
        let parsed = face.face();
        let scale = size / f64::from(parsed.units_per_em());
        let advance = parsed
            .glyph_hor_advance(GlyphId(0))
            .map_or(0., |n| f64::from(n) * scale);
        let end = self.width + if advance > 0. { advance } else { size * 0.6 };
        self.glyphs.push(Glyph {
            face: Arc::clone(face),
            id: GlyphId(0),
            missing: true,
            cluster,
            safe_break: true,
            scale,
            x: self.width,
            y: 0.,
            #[cfg(feature = "host-audio")]
            advance_end: end,
            #[cfg(feature = "host-audio")]
            rtl: _rtl,
        });
        self.width = end;
    }

    fn safe_cut(&self, at: usize, end: usize) -> bool {
        at == end
            || self
                .glyphs
                .get(self.glyphs.partition_point(|g| g.cluster.start < at))
                .is_some_and(|g| g.cluster.start == at && g.safe_break)
    }
}

pub(super) fn is_hard_break(ch: char) -> bool {
    matches!(
        ch,
        '\n' | '\r' | '\u{000b}' | '\u{000c}' | '\u{0085}' | '\u{2028}' | '\u{2029}'
    )
}

pub(super) fn paragraph_scripts(copy: &str) -> Vec<Script> {
    let mut scripts = vec![Script::Common; copy.len()];
    let mut last = Script::Common;
    for (offset, grapheme) in copy.grapheme_indices(true) {
        if let Some(script) = grapheme
            .chars()
            .map(|c| c.script())
            .find(|s| !matches!(s, Script::Common | Script::Inherited | Script::Unknown))
        {
            last = script;
        }
        scripts[offset..offset + grapheme.len()].fill(last);
    }
    if let Some(first) = scripts.iter().find(|&&s| s != Script::Common).copied() {
        let leading = scripts.partition_point(|&s| s == Script::Common);
        scripts[..leading].fill(first);
    }
    scripts
}

/// Whether the letters of a script look different beside others. Rustybuzz has
/// the same list, `has_arabic_joining` in `ot_shaper_use.rs`, but keeps it to
/// itself. If a later version adds a script there, it belongs here too.
fn joins(script: Script) -> bool {
    matches!(
        script,
        Script::Adlam
            | Script::Arabic
            | Script::Chorasmian
            | Script::Hanifi_Rohingya
            | Script::Mandaic
            | Script::Manichaean
            | Script::Mongolian
            | Script::Nko
            | Script::Old_Uyghur
            | Script::Phags_Pa
            | Script::Psalter_Pahlavi
            | Script::Sogdian
            | Script::Syriac
    )
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Shaper {
    pub(super) script: Script,
    pub(super) rtl: bool,
}

impl Shaper {
    pub(super) fn shape(
        &self,
        face: &ResolvedFace,
        copy: &str,
        before: &str,
        after: &str,
    ) -> GlyphBuffer {
        #[cfg(test)]
        tests::SHAPED.set(tests::SHAPED.get() + copy.len());
        let [before, after] = self.around(before, after);
        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(copy);
        buffer.set_pre_context(before);
        buffer.set_post_context(after);
        let direction = if self.rtl {
            Direction::RightToLeft
        } else {
            Direction::LeftToRight
        };
        let script = self.script.short_name().parse().expect("ISO 15924 script");
        buffer.set_direction(direction);
        buffer.set_script(script);
        buffer.set_language(language());
        buffer.set_flags(BufferFlags::REMOVE_DEFAULT_IGNORABLES);
        rustybuzz::shape_with_plan(face.face(), &face.plan(script, direction), buffer)
    }

    /// Of what stands before and after a text, the part that the shaper sees: for
    /// letters that join with others, the nearest five on each side.
    fn around<'t>(&self, before: &'t str, after: &'t str) -> [&'t str; 2] {
        if !joins(self.script) {
            return [""; 2];
        }
        let from = before.char_indices().rev().nth(4).map_or(0, |(at, _)| at);
        let to = after
            .char_indices()
            .nth(5)
            .map_or(after.len(), |(at, _)| at);
        [&before[from..], &after[..to]]
    }
}

/// Rustybuzz returns monotone clusters in visual order, reversed for RTL.
pub(super) fn glyph_ranges(glyphs: &GlyphBuffer, len: usize) -> Vec<(Range<usize>, Range<usize>)> {
    let infos = glyphs.glyph_infos();
    let rtl = infos
        .first()
        .zip(infos.last())
        .is_some_and(|(a, b)| a.cluster > b.cluster);
    let mut ranges = Vec::new();
    let mut i = 0;
    let mut previous = len;
    while let Some(info) = infos.get(i) {
        let next = i + infos[i..].partition_point(|glyph| glyph.cluster == info.cluster);
        let start = info.cluster as usize;
        let end = if rtl {
            previous
        } else {
            infos.get(next).map_or(len, |g| g.cluster as usize)
        };
        ranges.push((start..end, i..next));
        previous = start;
        i = next;
    }
    ranges
}

#[cfg(test)]
mod tests;
