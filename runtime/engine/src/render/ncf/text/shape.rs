//! Turns a paragraph into lines of glyphs: shaping, the faces that stand in
//! where a font has no glyph, and line breaks.
use super::paragraph::{Paragraph, compatible};
use crate::render::{
    face::language,
    ncf::{fonts::ResolvedFace, moment::Moment},
};
use icu_segmenter::LineSegmenter;
use rustybuzz::{BufferFlags, Direction, GlyphBuffer, UnicodeBuffer, ttf_parser::GlyphId};
use std::{ops::Range, sync::Arc};
use unicode_bidi::{Level, ParagraphBidiInfo};
use unicode_script::{Script, UnicodeScript};
use unicode_segmentation::UnicodeSegmentation;

impl Paragraph<'_, '_> {
    fn shape(
        &self,
        ctx: &Moment<'_>,
        range: Range<usize>,
        base: usize,
        scripts: &[Script],
        bidi: &ParagraphBidiInfo<'_>,
    ) -> Line {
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
            self.shape_group(
                ctx,
                &mut line,
                group.clone(),
                *script,
                level.is_rtl(),
                pre,
                post,
            );
        }
        line
    }

    fn shape_group(
        &self,
        ctx: &Moment<'_>,
        line: &mut Line,
        range: Range<usize>,
        script: Script,
        rtl: bool,
        pre: &str,
        post: &str,
    ) {
        let style = &self.runs[self.run_at(range.start)].style;
        let copy = &self.copy[range.clone()];
        let shaper = Shaper { script, rtl };
        let primary = shaper.shape(&style.face, copy, pre, post);
        let mut missing: Vec<_> = glyph_ranges(&primary, copy.len())
            .into_iter()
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

        line.requires_wrap_search = true;
        missing.sort_unstable_by_key(|range| range.start);
        let mut pieces: Vec<(Range<usize>, Option<Arc<ResolvedFace>>)> = Vec::new();
        for (start, cluster) in copy.grapheme_indices(true) {
            let end = start + cluster.len();
            let affected = missing
                .get(missing.partition_point(|range| range.end <= start))
                .is_some_and(|range| range.start < end);
            let face = if affected {
                let owner = &self.runs[self.run_at(range.start + start)];
                let request = &owner.style;
                let before = &self.copy[range.start - pre.len()..range.start + start];
                let after = &self.copy[range.start + end..range.end + post.len()];
                ctx.fonts
                    .fallback(&request.family, request.weight, cluster, |candidate| {
                        shaper
                            .shape(candidate, cluster, before, after)
                            .glyph_infos()
                            .iter()
                            .all(|glyph| glyph.glyph_id != 0)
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
            let paragraph_base = base;
            let hard = &self.copy[base..paragraph_end];
            let bidi = ParagraphBidiInfo::new(hard, Some(level));
            let scripts = paragraph_scripts(hard);
            let whole = self.shape(ctx, base..paragraph_end, paragraph_base, &scripts, &bidi);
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
                let monotone = !bidi.has_rtl()
                    && !whole.requires_wrap_search
                    && breaks.iter().all(|&(end, next)| {
                        whole.safe_cut(end, paragraph_end) && whole.safe_cut(next, paragraph_end)
                    });
                let mut first = 0;
                while first < breaks.len() {
                    let mut last = first;
                    let mut line = self.shape(
                        ctx,
                        base..breaks[first].0.max(base),
                        paragraph_base,
                        &scripts,
                        &bidi,
                    );
                    if line.width <= limit || !monotone {
                        for (candidate, &(end, _)) in breaks.iter().enumerate().skip(first + 1) {
                            let measured = self.shape(
                                ctx,
                                base..end.max(base),
                                paragraph_base,
                                &scripts,
                                &bidi,
                            );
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
            safe_break: false,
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
