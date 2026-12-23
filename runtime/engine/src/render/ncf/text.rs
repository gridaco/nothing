pub(super) mod measure;
#[cfg(feature = "skia-gpu")]
pub(super) mod outlines;

use super::fonts::{FontEnvironment, ResolvedFace};
use super::{Element, child, finite_scalar, moment::Moment, outline::Region};
use anyhow::{Context, Result, ensure};
use icu_segmenter::LineSegmenter;
use nothing_format::ncf::{self, NcfDocument, Sample, UnqualifiedAttributes};
use rustybuzz::{
    BufferFlags, Direction, GlyphBuffer, UnicodeBuffer,
    ttf_parser::{GlyphId, OutlineBuilder},
};
use skia_safe::{Path, PathBuilder, PathOp, Rect};
use std::collections::BTreeSet;
use std::{ops::Range, path::Path as FilePath, sync::Arc};
use unicode_bidi::{Level, ParagraphBidiInfo};
use unicode_script::{Script, UnicodeScript};
use unicode_segmentation::UnicodeSegmentation;

#[cfg(feature = "host-audio")]
use crate::render::text::edit::{EditGrapheme, EditLayout, EditLine};

use crate::font_report::{FontReportBuilder, FontUse};
use crate::render_policy::{self, RenderDiagnostic, RenderSourceLocation};

fn report_text_recovery(
    ctx: &Moment<'_>,
    owner: Element<'_, '_>,
    code: &str,
    recovery: &str,
    message: String,
) {
    let pos = owner.document().text_pos_at(owner.range().start);
    let mut diagnostic = RenderDiagnostic::new(code, "render", message);
    diagnostic.source = Some(RenderSourceLocation {
        file: ctx.file.doc.path().to_path_buf(),
        line: Some(pos.row),
        column: Some(pos.col),
    });
    diagnostic.recovery = Some(recovery.into());
    render_policy::record(diagnostic);
}

#[derive(Clone)]
struct Style {
    face: Arc<ResolvedFace>,
    family: String,
    size: f64,
    weight: u16,
    ink: usize,
}

struct Run<'a, 'input> {
    end: usize,
    style: Style,
    owner: Element<'a, 'input>,
}

#[derive(Default)]
struct Paragraph<'a, 'input> {
    copy: String,
    tabs: Vec<usize>,
    runs: Vec<Run<'a, 'input>>,
    fills: Vec<Option<Element<'a, 'input>>>,
}

pub(super) fn validate_base_fonts(ctx: &Moment<'_>, node: Element<'_, '_>) -> Result<()> {
    Paragraph::default().collect(ctx, node, false, None)?;
    Ok(())
}

fn font_request(
    sample: Sample<'_>,
    path: &FilePath,
    node: Element<'_, '_>,
    inherited_family: &str,
    inherited_weight: u16,
) -> Result<(String, u16)> {
    let family = sample.string(node, "font-family", inherited_family)?;
    let weight = sample.string(node, "font-weight", &inherited_weight.to_string())?;
    let weight = weight
        .parse::<u16>()
        .ok()
        .filter(|n| (1..=1000).contains(n))
        .with_context(|| {
            format!(
                "{}: font-weight must be an integer from 1 to 1000",
                ncf::location(path, node)
            )
        })?;
    Ok((family, weight))
}

pub(super) fn collect_missing_fonts(
    document: &NcfDocument,
    root: Element<'_, '_>,
    sample: Sample<'_>,
    fonts: &FontEnvironment,
    report: &mut FontReportBuilder,
) -> Result<()> {
    let mut inventory = FontInventory {
        path: document.path(),
        sample,
        fonts,
        report,
    };
    for text in root.descendants().filter(|node| node.has_tag_name("text")) {
        inventory.collect(text)?;
    }
    Ok(())
}

/// Discrete text tracks use authored family, weight and copy values. The
/// inventory covers any overlap of independently repeated style tracks.
pub(super) fn prepare_font_inputs(
    path: &FilePath,
    text: Element<'_, '_>,
    fonts: &FontEnvironment,
) -> Result<()> {
    let mut families = BTreeSet::from([text.unqualified_attribute("font-family").unwrap_or("")]);
    let mut weights = BTreeSet::from([text
        .unqualified_attribute("font-weight")
        .unwrap_or("400")
        .parse::<u16>()?]);
    let mut copy = BTreeSet::from([" "]);
    for node in text.descendants() {
        if node.is_text() {
            copy.extend(node.text());
        }
        families.extend(node.unqualified_attribute("font-family"));
        weights.extend(
            node.unqualified_attribute("font-weight")
                .and_then(|value| value.parse::<u16>().ok()),
        );
        if node.has_tag_name("key")
            && let Some(value) = node.unqualified_attribute("value")
        {
            match node
                .parent_element()
                .and_then(|track| track.unqualified_attribute("attributeName"))
            {
                Some("font-family") => {
                    families.insert(value);
                }
                Some("font-weight") => {
                    weights.insert(value.parse()?);
                }
                Some("value") => {
                    copy.insert(value);
                }
                _ => {}
            }
        }
    }
    // Adjacent character data and spans can meet inside one grapheme cluster.
    let literal = text
        .descendants()
        .filter(|node| node.is_text())
        .filter_map(|node| node.text())
        .collect::<String>();
    copy.insert(&literal);
    let clusters: BTreeSet<_> = copy
        .into_iter()
        .flat_map(|value| value.graphemes(true))
        .filter(|cluster| !cluster.contains(['\n', '\r']))
        .collect();
    for family in families {
        for &weight in &weights {
            let (primary, _) = fonts.primary(path, text, family, weight)?;
            let face = primary.face();
            for &cluster in &clusters {
                if cluster.chars().any(|ch| face.glyph_index(ch).is_none()) {
                    fonts.prepare_fallbacks(family, weight, cluster);
                }
            }
        }
    }
    Ok(())
}

struct FontInventory<'a, 'r> {
    path: &'a FilePath,
    sample: Sample<'a>,
    fonts: &'a FontEnvironment,
    report: &'r mut FontReportBuilder,
}

impl FontInventory<'_, '_> {
    fn collect(&mut self, text: Element<'_, '_>) -> Result<()> {
        let mut stack = vec![(text.children(), self.request(text, "", 400)?)];
        while let Some((children, (family, weight))) = stack.last_mut() {
            let Some(child) = children.next() else {
                stack.pop();
                continue;
            };
            if child.has_tag_name("span") {
                let request = self.request(child, family, *weight)?;
                stack.push((child.children(), request));
            } else if child.has_tag_name("animate")
                && child.unqualified_attribute("attributeName") == Some("font-family")
            {
                for key in child.children().filter(|key| key.has_tag_name("key")) {
                    let family = key.unqualified_attribute("value").with_context(|| {
                        format!(
                            "{}: missing font-family key value",
                            ncf::location(self.path, key)
                        )
                    })?;
                    if !self.fonts.has_family(family) {
                        self.record(key, family, None, None);
                    }
                }
            }
        }
        Ok(())
    }

    fn request(
        &mut self,
        node: Element<'_, '_>,
        inherited_family: &str,
        inherited_weight: u16,
    ) -> Result<(String, u16)> {
        let (family, weight) = font_request(
            self.sample,
            self.path,
            node,
            inherited_family,
            inherited_weight,
        )?;
        if node.has_tag_name("text")
            || node.has_unqualified_attribute("font-family")
            || node.has_unqualified_attribute("font-weight")
        {
            let (face, substituted) = self.fonts.primary(self.path, node, &family, weight)?;
            if substituted {
                self.record(node, &family, Some(weight), Some(&face.family));
            }
        }
        Ok((family, weight))
    }

    fn record(
        &mut self,
        node: Element<'_, '_>,
        family: &str,
        weight: Option<u16>,
        substitute: Option<&str>,
    ) {
        let position = node.document().text_pos_at(node.range().start);
        self.report.record(
            family,
            FontUse {
                file: self.path.to_owned(),
                line: position.row,
                column: position.col,
                element: node.tag_name().name().to_owned(),
                weight,
                substitute: substitute.map(str::to_owned),
            },
        );
    }
}

impl<'a, 'input> Paragraph<'a, 'input> {
    fn collect(
        &mut self,
        ctx: &Moment<'_>,
        node: Element<'a, 'input>,
        appearance: bool,
        replacement: Option<&str>,
    ) -> Result<Style> {
        let root = self.style(ctx, node, None, appearance)?;
        if child(node, "span").is_none() {
            self.append_leaf(ctx, node, &root, replacement)?;
            return Ok(root);
        }

        // Resume each owner's mixed content with its original style after a span.
        let mut stack = vec![(node, node.children(), root.clone())];
        while let Some((owner, children, style)) = stack.last_mut() {
            let Some(content) = children.next() else {
                stack.pop();
                continue;
            };
            if content.is_text() {
                self.append(content.text().expect("character data"), *owner, style);
            } else if content.has_tag_name("span") {
                let span = self.style(ctx, content, Some(style), appearance)?;
                if child(content, "span").is_some() {
                    stack.push((content, content.children(), span));
                } else {
                    self.append_leaf(ctx, content, &span, None)?;
                }
            }
        }
        Ok(root)
    }

    fn style(
        &mut self,
        ctx: &Moment<'_>,
        node: Element<'a, 'input>,
        parent: Option<&Style>,
        appearance: bool,
    ) -> Result<Style> {
        let (family, weight) = font_request(
            ctx.sample,
            ctx.file.doc.path(),
            node,
            parent.map_or("", |style| style.family.as_str()),
            parent.map_or(400, |style| style.weight),
        )?;
        let inherited = parent.filter(|style| {
            style.family == family
                && style.weight == weight
                && node.unqualified_attribute("font-family").is_none()
                && node.unqualified_attribute("font-weight").is_none()
        });
        let face = match inherited {
            Some(style) => Arc::clone(&style.face),
            None => {
                let (face, substituted) =
                    ctx.fonts
                        .primary(ctx.file.doc.path(), node, &family, weight)?;
                if substituted {
                    report_text_recovery(
                        ctx,
                        node,
                        "missing_font_family",
                        "font_substitute",
                        format!(
                            "missing font family {family:?} at weight {weight}; substitute {:?}",
                            face.family
                        ),
                    );
                }
                face
            }
        };
        let size = ctx.number(node, "font-size", parent.map(|s| s.size))?;
        let mut ink = parent.map_or(0, |s| s.ink);
        if appearance && let Some(fill) = child(node, "fill") {
            ink = self.fills.len();
            self.fills.push(Some(fill));
        }
        Ok(Style {
            face,
            family,
            size,
            weight,
            ink,
        })
    }

    fn append_leaf(
        &mut self,
        ctx: &Moment<'_>,
        node: Element<'a, 'input>,
        style: &Style,
        replacement: Option<&str>,
    ) -> Result<()> {
        if let Some(copy) = replacement {
            self.append(copy, node, style);
        } else {
            let base: String = node
                .children()
                .filter(|child| child.is_text())
                .filter_map(|n| n.text())
                .collect();
            let copy = ctx.string(node, "value", &base)?;
            self.append(&copy, node, style);
        }
        Ok(())
    }

    fn append(&mut self, copy: &str, owner: Element<'a, 'input>, style: &Style) {
        if !copy.is_empty() {
            for ch in copy.chars() {
                if ch == '\t' {
                    self.tabs.push(self.copy.len());
                    self.copy.push_str("    ");
                } else {
                    self.copy.push(ch);
                }
            }
            self.runs.push(Run {
                end: self.copy.len(),
                style: style.clone(),
                owner,
            });
        }
    }

    fn run_at(&self, pos: usize) -> usize {
        self.runs.partition_point(|r| r.end <= pos)
    }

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

    fn source_offset(&self, offset: usize) -> usize {
        offset - 3 * self.tabs.partition_point(|&tab| tab + 4 <= offset)
    }

    fn lines(&self, ctx: &Moment<'_>, max_width: Option<f64>, level: Level) -> Vec<Line> {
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

struct Glyph {
    face: Arc<ResolvedFace>,
    id: GlyphId,
    missing: bool,
    cluster: Range<usize>,
    safe_break: bool,
    x: f64,
    y: f64,
    scale: f64,
    #[cfg(feature = "host-audio")]
    advance_end: f64,
    #[cfg(feature = "host-audio")]
    rtl: bool,
}

#[derive(Default)]
struct Line {
    next: usize,
    width: f64,
    glyphs: Vec<Glyph>,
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

fn is_hard_break(ch: char) -> bool {
    matches!(
        ch,
        '\n' | '\r' | '\u{000b}' | '\u{000c}' | '\u{0085}' | '\u{2028}' | '\u{2029}'
    )
}

fn compatible(a: &Style, b: &Style) -> bool {
    a.size == b.size && (Arc::ptr_eq(&a.face, &b.face) || a.face.same_font(&b.face))
}

fn paragraph_scripts(copy: &str) -> Vec<Script> {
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

struct Shaper {
    script: Script,
    rtl: bool,
}

impl Shaper {
    fn shape(&self, face: &ResolvedFace, copy: &str, before: &str, after: &str) -> GlyphBuffer {
        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(copy);
        buffer.set_pre_context(before);
        buffer.set_post_context(after);
        buffer.set_direction(if self.rtl {
            Direction::RightToLeft
        } else {
            Direction::LeftToRight
        });
        buffer.set_script(self.script.short_name().parse().expect("ISO 15924 script"));
        buffer.set_language("und".parse().expect("OpenType language"));
        buffer.set_flags(BufferFlags::REMOVE_DEFAULT_IGNORABLES);
        rustybuzz::shape(&face.face(), &[], buffer)
    }
}

/// Rustybuzz returns monotone clusters in visual order, reversed for RTL.
fn glyph_ranges(glyphs: &GlyphBuffer, len: usize) -> Vec<(Range<usize>, Range<usize>)> {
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

struct Outline {
    path: PathBuilder,
    x: f64,
    y: f64,
    scale: f64,
}

impl Outline {
    fn point(&self, x: f32, y: f32) -> (f32, f32) {
        (
            (self.x + f64::from(x) * self.scale) as f32,
            (self.y - f64::from(y) * self.scale) as f32,
        )
    }
}

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path.move_to(self.point(x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.path.line_to(self.point(x, y));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.path.quad_to(self.point(x1, y1), self.point(x, y));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.path
            .cubic_to(self.point(x1, y1), self.point(x2, y2), self.point(x, y));
    }
    fn close(&mut self) {
        self.path.close();
    }
}

pub(super) struct TextGeometry<'a, 'input> {
    pub(super) region: Region,
    pub(super) fills: Vec<(Region, Element<'a, 'input>)>,
    pub(super) bounds: Rect,
}

struct PositionedText<'a, 'input> {
    paragraph: Paragraph<'a, 'input>,
    lines: Vec<Line>,
    origin: [f64; 2],
    anchor: f64,
    step: f64,
    bounds: Rect,
    #[cfg(feature = "host-audio")]
    ascent: f64,
    #[cfg(feature = "host-audio")]
    descent: f64,
    #[cfg(feature = "host-audio")]
    size: f64,
}

impl PositionedText<'_, '_> {
    fn line_origin(&self, index: usize, width: f64) -> [f64; 2] {
        [
            self.origin[0] - width * self.anchor,
            self.origin[1] + index as f64 * self.step,
        ]
    }
}

fn positioned<'a, 'input>(
    ctx: &Moment<'_>,
    node: Element<'a, 'input>,
    appearance: bool,
    replacement: Option<&str>,
) -> Result<PositionedText<'a, 'input>> {
    let mut paragraph = Paragraph::default();
    let shape = node.parent_element().context("text needs a shape owner")?;
    paragraph.fills.push(child(shape, "fill"));
    let style = paragraph.collect(ctx, node, appearance, replacement)?;

    let direction = match ctx.string(node, "direction", "ltr")?.as_str() {
        "ltr" => Level::ltr(),
        "rtl" => Level::rtl(),
        name => anyhow::bail!("{}", ctx.error(node, format!("unknown direction {name}"))),
    };
    let anchor = match ctx.string(node, "text-anchor", "start")?.as_str() {
        "start" => {
            if direction.is_rtl() {
                1.
            } else {
                0.
            }
        }
        "middle" => 0.5,
        "end" => {
            if direction.is_ltr() {
                1.
            } else {
                0.
            }
        }
        name => anyhow::bail!("{}", ctx.error(node, format!("unknown text anchor {name}"))),
    };
    let x = ctx.number(node, "x", Some(0.))?;
    let y = ctx.number(node, "y", Some(0.))?;
    let step = ctx.number(node, "line-height", Some(1.2 * style.size))?;
    let width = node
        .unqualified_attribute("inline-size")
        .map(|_| ctx.number(node, "inline-size", None))
        .transpose()?;

    for (begin, grapheme) in paragraph.copy.grapheme_indices(true) {
        let first = &paragraph.runs[paragraph.run_at(begin)];
        for run in
            &paragraph.runs[paragraph.run_at(begin)..=paragraph.run_at(begin + grapheme.len() - 1)]
        {
            ensure!(
                compatible(&first.style, &run.style),
                "{}",
                ctx.error(run.owner, "a font or size change splits a grapheme cluster")
            );
        }
    }

    let lines = paragraph.lines(ctx, width, direction);
    for glyph in lines
        .iter()
        .flat_map(|line| &line.glyphs)
        .filter(|g| g.missing)
    {
        let owner = &paragraph.runs[paragraph.run_at(glyph.cluster.start)];
        let copy = &paragraph.copy[glyph.cluster.clone()];
        let start = paragraph.source_offset(glyph.cluster.start);
        let end = paragraph.source_offset(glyph.cluster.end);
        report_text_recovery(
            ctx,
            owner.owner,
            "missing_glyph",
            "missing_glyph",
            format!(
                "missing glyph for {copy:?} at text bytes {start}..{end} for {:?} at weight {}",
                owner.style.family, owner.style.weight
            ),
        );
    }

    let box_width = width.unwrap_or_else(|| lines.iter().map(|line| line.width).fold(0., f64::max));
    let left = x - box_width * anchor;
    let root_face = style.face.face();
    let metrics = root_face.tables().hhea;
    let units = style.size / f64::from(root_face.units_per_em());
    let ascent = f64::from(metrics.ascender) * units;
    let descent = -f64::from(metrics.descender) * units;
    let last_baseline = y + (lines.len() - 1) as f64 * step;
    let bounds = Rect::new(
        finite_scalar(left)?,
        finite_scalar(y - ascent)?,
        finite_scalar(left + box_width)?,
        finite_scalar(last_baseline + descent)?,
    );
    Ok(PositionedText {
        paragraph,
        lines,
        origin: [x, y],
        anchor,
        step,
        bounds,
        #[cfg(feature = "host-audio")]
        ascent,
        #[cfg(feature = "host-audio")]
        descent,
        #[cfg(feature = "host-audio")]
        size: style.size,
    })
}

pub(super) fn geometry<'a, 'input>(
    ctx: &Moment<'_>,
    node: Element<'a, 'input>,
    appearance: bool,
) -> Result<TextGeometry<'a, 'input>> {
    let replacement = ctx.copy(node);
    let layout = positioned(ctx, node, appearance, replacement)?;
    let paragraph = &layout.paragraph;
    let mut ink = vec![Path::new(); paragraph.fills.len()];
    let mut build =
        || outline(ctx, &layout, &mut ink, appearance, replacement.is_some()).map(Region::from);
    #[cfg(feature = "skia-gpu")]
    let region = if let Some(batch) = ctx.brushes.filter(|_| appearance && replacement.is_none()) {
        batch.cache.outlines.resolve(&layout, build)?
    } else {
        build()?
    };
    #[cfg(not(feature = "skia-gpu"))]
    let region = build()?;
    // Without a fill override the one paint covers the complete glyph outline.
    let fills = if appearance && let [Some(node)] = paragraph.fills.as_slice() {
        vec![(region.clone(), *node)]
    } else {
        ink.into_iter()
            .map(Region::from)
            .zip(paragraph.fills.iter().copied())
            .filter_map(|(region, node)| node.map(|node| (region, node)))
            .collect()
    };
    Ok(TextGeometry {
        region,
        fills,
        bounds: layout.bounds,
    })
}

fn outline(
    ctx: &Moment<'_>,
    layout: &PositionedText<'_, '_>,
    ink: &mut [Path],
    appearance: bool,
    editing: bool,
) -> Result<Path> {
    let paragraph = &layout.paragraph;
    let mut path = Path::new();
    let separate_ink = appearance && ink.len() > 1;
    for (i, line) in layout.lines.iter().enumerate() {
        let [left, baseline] = layout.line_origin(i, line.width);
        finite_scalar(left)?;
        finite_scalar(baseline)?;
        for glyph in &line.glyphs {
            let run = paragraph.run_at(glyph.cluster.start);
            let first = &paragraph.runs[run];
            if appearance {
                for run in &paragraph.runs[run..=paragraph.run_at(glyph.cluster.end - 1)] {
                    ensure!(
                        first.style.ink == run.style.ink,
                        "{}",
                        ctx.error(
                            run.owner,
                            "a shaped glyph cluster crosses a span fill boundary"
                        )
                    );
                }
            }
            let source = &paragraph.copy[glyph.cluster.clone()];
            let face = glyph.face.face();
            let mut outline = Outline {
                path: PathBuilder::new(),
                x: left + glyph.x,
                y: baseline - glyph.y,
                scale: glyph.scale,
            };
            let glyph_path = if face.outline_glyph(glyph.id, &mut outline).is_some() {
                outline.path.detach()
            } else if glyph.missing {
                let em = glyph.scale * f64::from(face.units_per_em());
                let x = outline.x;
                let y = outline.y;
                let mut mark = PathBuilder::new();
                mark.add_rect(
                    Rect::new(
                        finite_scalar(x + em * 0.1)?,
                        finite_scalar(y - em * 0.7)?,
                        finite_scalar(x + em * 0.5)?,
                        finite_scalar(y)?,
                    ),
                    None,
                    None,
                );
                mark.detach()
            } else {
                ensure!(
                    source
                        .chars()
                        .all(|ch| ch.is_whitespace() || ch.is_control())
                        || editing,
                    "{}",
                    ctx.error(
                        first.owner,
                        format!(
                            "glyph has no usable monochrome outline at text bytes {}..{}",
                            paragraph.source_offset(glyph.cluster.start),
                            paragraph.source_offset(glyph.cluster.end),
                        )
                    )
                );
                continue;
            };
            ensure!(
                glyph_path.is_finite(),
                "{}",
                ctx.error(first.owner, "glyph exceeds native coordinates")
            );
            path = union(&path, &glyph_path)?;
            if separate_ink && paragraph.fills[first.style.ink].is_some() {
                let fill = &mut ink[first.style.ink];
                *fill = union(fill, &glyph_path)?;
            }
        }
    }
    Ok(path)
}

/// Use the painter's positioned glyph clusters to return source-byte editing
/// geometry. Tabs contribute four layout spaces and remain one editable unit.
#[cfg(feature = "host-audio")]
pub(super) fn editor_layout(
    ctx: &Moment<'_>,
    node: Element<'_, '_>,
    replacement: Option<&str>,
) -> Result<Option<(String, EditLayout)>> {
    use super::elements;
    if child(node, "span").is_some()
        || elements(node).any(|child| {
            child.has_tag_name("animate")
                && child.unqualified_attribute("attributeName") == Some("value")
        })
        || node
            .children()
            .filter(|child| child.is_text())
            .nth(1)
            .is_some()
    {
        return Ok(None);
    }
    let source = replacement.unwrap_or_else(|| {
        node.children()
            .find_map(|child| if child.is_text() { child.text() } else { None })
            .unwrap_or("")
    });
    let layout = positioned(ctx, node, false, replacement)?;
    let mut offset = 0;
    let expanded: Vec<_> = source
        .grapheme_indices(true)
        .map(|(start, grapheme)| {
            let width = grapheme.len() + 3 * grapheme.bytes().filter(|&c| c == b'\t').count();
            let range = offset..offset + width;
            offset += width;
            (
                start..start + grapheme.len(),
                range,
                grapheme.chars().all(is_hard_break),
            )
        })
        .collect();
    let mut remaining = expanded.as_slice();
    let lines: Vec<_> = layout
        .lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let [left, baseline] = layout.line_origin(index, line.width);
            let count = remaining.partition_point(|(_, expanded, _)| expanded.start < line.next);
            let (graphemes, rest) = remaining.split_at(count);
            remaining = rest;
            let edges = line.edit_edges(graphemes.iter().map(|(_, expanded, _)| expanded));
            EditLine {
                start: graphemes
                    .first()
                    .map_or(source.len(), |(bytes, _, _)| bytes.start),
                left,
                top: baseline - layout.ascent,
                bottom: baseline + layout.descent,
                graphemes: graphemes
                    .iter()
                    .zip(edges)
                    .map(|((bytes, _, newline), x)| EditGrapheme {
                        bytes: bytes.clone(),
                        edges: [left + x[0], left + x[1]],
                        newline: *newline,
                    })
                    .collect(),
            }
        })
        .collect();
    let bounds = [
        layout.bounds.left,
        layout.bounds.top,
        layout.bounds.right,
        layout.bounds.bottom,
    ]
    .map(f64::from);
    Ok(Some((
        source.to_owned(),
        EditLayout::from_visual_lines(source, bounds, layout.size * 0.3, lines),
    )))
}

#[cfg(feature = "host-audio")]
impl Line {
    fn edit_edges<'a>(&self, ranges: impl Iterator<Item = &'a Range<usize>>) -> Vec<[f64; 2]> {
        let ranges: Vec<_> = ranges.collect();
        let mut edges = vec![[self.width; 2]; ranges.len()];
        let mut extents = vec![false; ranges.len()];
        let mut leading = 0.;
        let mut index = 0;
        while let Some(first) = self.glyphs.get(index) {
            let next = index
                + self.glyphs[index..].partition_point(|g| g.cluster.start == first.cluster.start);
            let trailing = self.glyphs[next - 1].advance_end;
            let begin = ranges.partition_point(|range| range.end <= first.cluster.start);
            let end = ranges.partition_point(|range| range.start < first.cluster.end);
            let [from, to] = if first.rtl {
                [trailing, leading]
            } else {
                [leading, trailing]
            };
            for (offset, r) in ranges[begin..end].iter().enumerate() {
                let at = begin + offset;
                let interpolate = |n| from + (to - from) * (n as f64 / (end - begin) as f64);
                if !extents[at] || r.start >= first.cluster.start {
                    edges[at][0] = interpolate(offset);
                }
                if !extents[at] || r.end <= first.cluster.end {
                    edges[at][1] = interpolate(offset + 1);
                }
                extents[at] = true;
            }
            leading = trailing;
            index = next;
        }
        let mut end = 0.;
        for (edge, has_extent) in edges.iter_mut().zip(extents) {
            if !has_extent {
                *edge = [end; 2];
            }
            end = edge[1];
        }
        edges
    }
}

fn union(a: &Path, b: &Path) -> Result<Path> {
    if a.is_empty() {
        return Ok(b.clone());
    }
    a.op(b, PathOp::Union)
        .context("could not combine positioned glyphs")
}

#[test]
fn rig_text_and_span_targets_move_and_wrap_the_same_copy() -> Result<()> {
    use super::Scene;
    use crate::project::FrameRate;
    use nothing_format::fonts::FontBindings;

    let dir = tempfile::tempdir()?;
    let root = dir.path();
    std::fs::write(
        root.join("arithmetic.ttf"),
        include_bytes!("../../../../../ncf/conformance/attached-drawables/arithmetic.ttf"),
    )?;
    std::fs::write(
        root.join("ncf-fonts.json"),
        r#"[{"family":"NCF Arithmetic","weight":400,"path":"arithmetic.ttf"}]"#,
    )?;
    let source = r##"<scene width="200" height="120" frame-rate="24" background="#FFFFFFFF">
  <group>
    <morph id="move">
      <animate attributeName="weight" fill="freeze">
        <key frame="0" value="0" ease="hold"/>
        <key frame="1" value="2" ease="hold"/>
        <key frame="2" value="1"/>
      </animate>
    </morph>
    <shape>
      <text x="10" y="30" font-family="NCF Arithmetic" font-size="20" inline-size="120" line-height="24">A<span font-size="20">B<morph-target morph="move" font-size="30"/></span> C<morph-target morph="move" x="50" y="40" font-size="24" inline-size="68" line-height="36"/></text>
      <fill><paint><solid color="#000000FF"/></paint></fill>
    </shape>
  </group>
</scene>"##;
    let prepare = |source: String| {
        Scene::prepare(
            Arc::new(NcfDocument::parse(root.join("caption.nothing"), source)?),
            Arc::new(FontBindings::load(root, &mut |_| {})?),
            &mut |_| unreachable!(),
            &mut |_| {},
        )
    };
    let scene = prepare(source.into())?;
    let paint = |scene: &Scene, frame| scene.paint_rig_cpu(frame, FrameRate(24, 1));
    // Arithmetic advances by 0.6 em per letter and space. The span's B
    // rises above its neighbors. At frame 1 the width shrinks to 16 and
    // C wraps to the next baseline, y = 50 + 48 = 98.
    let channel = |rgba: &[u8], x: usize, y: usize| rgba[4 * (y * 200 + x)];
    let (_, rest) = paint(&scene, 0)?;
    assert_eq!(channel(&rest, 16, 22), 0);
    assert_eq!(channel(&rest, 39, 22), 255);
    assert_eq!(channel(&rest, 53, 22), 0);
    let (_, wrap) = paint(&scene, 1)?;
    assert_eq!(channel(&wrap, 16, 22), 255);
    assert_eq!(channel(&wrap, 100, 42), 0);
    assert_eq!(channel(&wrap, 124, 29), 0);
    assert_eq!(channel(&wrap, 100, 90), 0);
    let (_, moved) = paint(&scene, 2)?;
    assert_eq!(channel(&moved, 58, 32), 0);
    assert_eq!(channel(&moved, 80, 24), 0);
    assert_eq!(channel(&moved, 90, 32), 255);
    assert_eq!(channel(&moved, 108, 32), 0);

    // A positive endpoint can extrapolate to zero. Refuse just the
    // offending sample, locating the target on the text or on its span.
    for (size, column) in [("30", 129), ("24", 181)] {
        let caption = source.replace(&format!(r#"font-size="{size}""#), r#"font-size="10""#);
        let scene = prepare(caption)?;
        let err = paint(&scene, 1).unwrap_err();
        let expected = format!("11:{column}: <morph-target>: font-size reaches 0 at frame 1");
        assert!(format!("{err:#}").contains(&expected), "{err:#}");
        paint(&scene, 2)?;
        assert!(paint(&scene, 0)?.1 == rest);
    }
    Ok(())
}

#[test]
fn deep_spans_restore_enclosing_runs_and_font_requests() -> Result<()> {
    use super::Scene;
    use nothing_format::fonts::FontBindings;

    let dir = tempfile::tempdir()?;
    let root = dir.path();
    std::fs::write(
        root.join("arithmetic.ttf"),
        include_bytes!("../../../../../ncf/conformance/attached-drawables/arithmetic.ttf"),
    )?;
    std::fs::write(
        root.join("ncf-fonts.json"),
        r#"[{"family":"NCF Arithmetic","weight":400,"path":"arithmetic.ttf"}]"#,
    )?;
    let source = format!(
        r##"<scene width="100" height="100"><shape>
<text font-family="NCF Arithmetic" font-size="12">A<span font-size="16">B{}<span font-size="20">C</span>{}D<fill><paint><solid color="#FFFFFFFF"/></paint></fill></span>E</text>
</shape></scene>"##,
        "<span>".repeat(4096),
        "</span>".repeat(4096),
    );
    let document = NcfDocument::parse(root.join("deep.nothing"), source)?;
    let scene = Scene::prepare(
        Arc::new(document),
        Arc::new(FontBindings::load(root, &mut |_| {})?),
        &mut |_| unreachable!(),
        &mut |_| {},
    )?;
    let mut report = FontReportBuilder::new(root);
    scene.collect_missing_fonts(&mut report)?;
    assert!(report.finish().missing_families.is_empty());
    scene.visit_base_text(&scene.file, |ctx, node| {
        let mut paragraph = Paragraph::default();
        paragraph.fills.push(None);
        let style = paragraph.collect(ctx, node, true, None)?;
        assert_eq!(style.size, 12.);
        assert_eq!(paragraph.copy, "ABCDE");
        let runs: Vec<_> = paragraph
            .runs
            .iter()
            .map(|run| (run.style.size, run.style.ink))
            .collect();
        assert_eq!(runs, [(12., 0), (16., 1), (20., 1), (16., 1), (12., 0)]);
        Ok(())
    })
}
