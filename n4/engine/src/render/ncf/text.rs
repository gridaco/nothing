use super::{Element, PictureContext, child, finite_scalar};
use anyhow::{Context, Result, ensure};
use icu_segmenter::LineSegmenter;
use n4_format::fonts::FontBinding;
use rustybuzz::{
    Direction, Face, UnicodeBuffer,
    ttf_parser::{GlyphId, OutlineBuilder},
};
use skia_safe::{Path, PathBuilder, PathOp, Rect};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

#[cfg(feature = "host-audio")]
use crate::render::text::edit::{EditGrapheme, EditLayout, EditLine};

#[derive(Clone)]
struct Style<'fonts> {
    binding: &'fonts FontBinding,
    family: String,
    size: f64,
    weight: u16,
    ink: usize,
}

struct Run<'fonts, 'a, 'input> {
    end: usize,
    style: Style<'fonts>,
    owner: Element<'a, 'input>,
}

#[derive(Default)]
struct Paragraph<'fonts, 'a, 'input> {
    copy: String,
    runs: Vec<Run<'fonts, 'a, 'input>>,
    fills: Vec<Option<Element<'a, 'input>>>,
}

pub(super) fn validate_base_fonts(ctx: &PictureContext<'_>, node: Element<'_, '_>) -> Result<()> {
    Paragraph::default().collect(ctx, node, None, false, None)?;
    Ok(())
}

impl<'fonts, 'a, 'input> Paragraph<'fonts, 'a, 'input> {
    fn collect(
        &mut self,
        ctx: &PictureContext<'fonts>,
        node: Element<'a, 'input>,
        parent: Option<&Style<'fonts>>,
        appearance: bool,
        replacement: Option<&str>,
    ) -> Result<Style<'fonts>> {
        let family = ctx.string(
            node,
            "font-family",
            parent.map_or("", |s| s.family.as_str()),
        )?;
        let weight = ctx.string(
            node,
            "font-weight",
            &parent.map_or(400, |s| s.weight).to_string(),
        )?;
        let weight = weight
            .parse::<u16>()
            .ok()
            .filter(|n| (1..=1000).contains(n))
            .with_context(|| ctx.error(node, "font-weight must be an integer from 1 to 1000"))?;
        let binding = ctx.fonts.get(&family, weight).with_context(|| {
            ctx.error(
                node,
                format!("missing font binding for {family:?} at weight {weight}"),
            )
        })?;
        let size = ctx
            .sample
            .scalar(node, "font-size", parent.map(|s| s.size))?;
        let mut ink = parent.map_or(0, |s| s.ink);
        if appearance && let Some(fill) = child(node, "fill") {
            ink = self.fills.len();
            self.fills.push(Some(fill));
        }
        let style = Style {
            binding,
            family,
            size,
            weight,
            ink,
        };
        face(ctx, node, binding)?;
        if child(node, "span").is_some() {
            for content in node.children() {
                if content.is_text() {
                    self.append(content.text().expect("character data"), node, &style);
                } else if content.has_tag_name("span") {
                    self.collect(ctx, content, Some(&style), appearance, None)?;
                }
            }
        } else if let Some(copy) = replacement {
            self.append(copy, node, &style);
        } else {
            let base: String = node
                .children()
                .filter(|child| child.is_text())
                .filter_map(|n| n.text())
                .collect();
            let copy = ctx.string(node, "value", &base)?;
            self.append(&copy, node, &style);
        }
        Ok(style)
    }

    fn append(&mut self, copy: &str, owner: Element<'a, 'input>, style: &Style<'fonts>) {
        if !copy.is_empty() {
            for ch in copy.chars() {
                if ch == '\t' {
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

    fn shape(&self, ctx: &PictureContext<'_>, range: Range<usize>) -> Result<Line> {
        let mut line = Line {
            next: range.end,
            shaped: range,
            ..Line::default()
        };
        let mut start = line.shaped.start;
        while start < line.shaped.end {
            let run = self.run_at(start);
            let first = &self.runs[run];
            let style = &first.style;
            let mut last = run;
            while self.runs[last].end < line.shaped.end {
                let next = &self.runs[last + 1].style;
                if !std::ptr::eq(next.binding, style.binding) || next.size != style.size {
                    break;
                }
                last += 1;
            }
            let end = self.runs[last].end.min(line.shaped.end);
            let face = face(ctx, first.owner, style.binding)?;
            let scale = style.size / f64::from(face.units_per_em());
            let mut buffer = UnicodeBuffer::new();
            buffer.push_str(&self.copy[start..end]);
            buffer.set_direction(Direction::LeftToRight);
            buffer.set_script(rustybuzz::script::LATIN);
            buffer.set_language("und".parse().expect("OpenType language"));
            let glyphs = rustybuzz::shape(&face, &[], buffer);
            let infos = glyphs.glyph_infos();
            for (i, (info, pos)) in infos.iter().zip(glyphs.glyph_positions()).enumerate() {
                let cluster_start = start + info.cluster as usize;
                let cluster_end = infos[i + 1..]
                    .iter()
                    .find(|g| g.cluster != info.cluster)
                    .map_or(end, |g| start + g.cluster as usize);
                let end = line.width + f64::from(pos.x_advance) * scale;
                line.glyphs.push(Glyph {
                    id: GlyphId(info.glyph_id as u16),
                    cluster: cluster_start..cluster_end,
                    safe_break: !info.unsafe_to_break(),
                    scale,
                    x: line.width + f64::from(pos.x_offset) * scale,
                    y: f64::from(pos.y_offset) * scale,
                    #[cfg(feature = "host-audio")]
                    advance_end: end,
                });
                line.has_negative_advance |= pos.x_advance < 0;
                line.width = end;
            }
            start = end;
        }
        Ok(line)
    }

    fn lines(&self, ctx: &PictureContext<'_>, max_width: Option<f64>) -> Result<Vec<Line>> {
        let mut lines = Vec::new();
        let segmenter = LineSegmenter::new_dictionary(Default::default());
        let mut base = 0;
        for hard in self.copy.split('\n') {
            let paragraph_end = base + hard.len();
            let whole = self.shape(ctx, base..paragraph_end)?;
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
                let monotone = !whole.has_negative_advance
                    && breaks.iter().all(|&(end, next)| {
                        whole.safe_cut(end, paragraph_end) && whole.safe_cut(next, paragraph_end)
                    });
                let mut first = 0;
                while first < breaks.len() {
                    let mut last = first;
                    let mut line = self.shape(ctx, base..breaks[first].0.max(base))?;
                    if line.width <= limit || !monotone {
                        for (candidate, &(end, _)) in breaks.iter().enumerate().skip(first + 1) {
                            let measured = self.shape(ctx, base..end.max(base))?;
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
            line.next = paragraph_end + usize::from(paragraph_end < self.copy.len());
            base = line.next;
        }
        Ok(lines)
    }
}

struct Glyph {
    id: GlyphId,
    cluster: Range<usize>,
    safe_break: bool,
    x: f64,
    y: f64,
    scale: f64,
    #[cfg(feature = "host-audio")]
    advance_end: f64,
}

#[derive(Default)]
struct Line {
    shaped: Range<usize>,
    next: usize,
    width: f64,
    glyphs: Vec<Glyph>,
    has_negative_advance: bool,
}

impl Line {
    fn safe_cut(&self, at: usize, end: usize) -> bool {
        at == end
            || self
                .glyphs
                .get(self.glyphs.partition_point(|g| g.cluster.start < at))
                .is_some_and(|g| g.cluster.start == at && g.safe_break)
    }
}

fn face<'a>(
    ctx: &PictureContext<'_>,
    owner: Element<'_, '_>,
    binding: &'a FontBinding,
) -> Result<Face<'a>> {
    let face = Face::from_slice(&binding.bytes, binding.face_index).with_context(|| {
        ctx.error(
            owner,
            format!(
                "invalid font face {} in {}",
                binding.face_index,
                binding.path.display()
            ),
        )
    })?;
    ensure!(
        !face.is_variable(),
        "{}",
        ctx.error(
            owner,
            "variable font instances are outside the first N4 NCF profile"
        )
    );
    Ok(face)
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
    pub(super) path: Path,
    pub(super) fills: Vec<(Path, Element<'a, 'input>)>,
    pub(super) bounds: Rect,
}

struct PositionedText<'fonts, 'a, 'input> {
    paragraph: Paragraph<'fonts, 'a, 'input>,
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

impl PositionedText<'_, '_, '_> {
    fn line_origin(&self, index: usize, width: f64) -> [f64; 2] {
        [
            self.origin[0] - width * self.anchor,
            self.origin[1] + index as f64 * self.step,
        ]
    }
}

fn positioned<'fonts, 'a, 'input>(
    ctx: &PictureContext<'fonts>,
    node: Element<'a, 'input>,
    appearance: bool,
    replacement: Option<&str>,
) -> Result<PositionedText<'fonts, 'a, 'input>> {
    let mut paragraph = Paragraph::default();
    let shape = node.parent_element().context("text needs a shape owner")?;
    paragraph.fills.push(child(shape, "fill"));
    let style = paragraph.collect(ctx, node, None, appearance, replacement)?;

    ensure!(
        ctx.string(node, "direction", "ltr")? == "ltr"
            && (replacement.is_some()
                || paragraph.copy.chars().all(|c| c.is_ascii()
                    || matches!(c, '\u{00a0}'..='\u{024f}' | '\u{0300}'..='\u{036f}'))),
        "{}",
        ctx.error(
            node,
            "the first N4 NCF profile supports horizontal LTR Latin text"
        )
    );
    let anchor = match ctx.string(node, "text-anchor", "start")?.as_str() {
        "start" => 0.,
        "middle" => 0.5,
        "end" => 1.,
        name => anyhow::bail!("{}", ctx.error(node, format!("unknown text anchor {name}"))),
    };
    let x = ctx.sample.scalar(node, "x", Some(0.))?;
    let y = ctx.sample.scalar(node, "y", Some(0.))?;
    let step = ctx
        .sample
        .scalar(node, "line-height", Some(1.2 * style.size))?;
    let width = node
        .attribute("inline-size")
        .map(|_| ctx.sample.scalar(node, "inline-size", None))
        .transpose()?;

    for (begin, grapheme) in paragraph.copy.grapheme_indices(true) {
        let first = &paragraph.runs[paragraph.run_at(begin)];
        for run in
            &paragraph.runs[paragraph.run_at(begin)..=paragraph.run_at(begin + grapheme.len() - 1)]
        {
            ensure!(
                std::ptr::eq(first.style.binding, run.style.binding)
                    && first.style.size == run.style.size,
                "{}",
                ctx.error(run.owner, "a font or size change splits a grapheme cluster")
            );
        }
    }

    let lines = paragraph.lines(ctx, width)?;
    let box_width = width.unwrap_or_else(|| lines.iter().map(|line| line.width).fold(0., f64::max));
    let left = x - box_width * anchor;
    let root_face = face(ctx, node, style.binding)?;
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
    ctx: &PictureContext<'_>,
    node: Element<'a, 'input>,
    appearance: bool,
) -> Result<TextGeometry<'a, 'input>> {
    let replacement = ctx.copy(node);
    let layout = positioned(ctx, node, appearance, replacement)?;
    let paragraph = &layout.paragraph;
    let mut path = Path::new();
    let mut ink = vec![Path::new(); paragraph.fills.len()];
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
            ensure!(
                replacement.is_some() || glyph.id != GlyphId(0),
                "{}",
                ctx.error(first.owner, format!("missing glyph for {source:?}"))
            );
            let face = face(ctx, first.owner, first.style.binding)?;
            let mut outline = Outline {
                path: PathBuilder::new(),
                x: left + glyph.x,
                y: baseline - glyph.y,
                scale: glyph.scale,
            };
            if face.outline_glyph(glyph.id, &mut outline).is_none() {
                ensure!(
                    replacement.is_some() || source.chars().all(char::is_whitespace),
                    "{}",
                    ctx.error(first.owner, "glyph has no usable monochrome outline")
                );
                continue;
            }
            let glyph_path = outline.path.detach();
            ensure!(
                glyph_path.is_finite(),
                "{}",
                ctx.error(first.owner, "glyph exceeds native coordinates")
            );
            path = union(&path, &glyph_path)?;
            if appearance && paragraph.fills[first.style.ink].is_some() {
                let fill = &mut ink[first.style.ink];
                *fill = union(fill, &glyph_path)?;
            }
        }
    }
    let fills = ink
        .into_iter()
        .zip(paragraph.fills.iter().copied())
        .filter_map(|(region, node)| node.map(|node| (region, node)))
        .collect();
    Ok(TextGeometry {
        path,
        fills,
        bounds: layout.bounds,
    })
}

/// Use the painter's positioned glyph clusters to return source-byte editing
/// geometry. Tabs contribute four layout spaces and remain one editable unit.
#[cfg(feature = "host-audio")]
pub(super) fn editor_layout(
    ctx: &PictureContext<'_>,
    node: Element<'_, '_>,
    replacement: Option<&str>,
) -> Result<Option<(String, EditLayout)>> {
    use super::elements;
    if child(node, "span").is_some()
        || elements(node).any(|child| {
            child.has_tag_name("animate") && child.attribute("attributeName") == Some("value")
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
            (start..start + grapheme.len(), range, grapheme == "\n")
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
            let boundaries: Vec<_> = graphemes
                .iter()
                .map(|(_, expanded, _)| expanded.start)
                .chain(graphemes.last().map(|(_, expanded, _)| expanded.end))
                .collect();
            let edges = line.edit_edges(&boundaries);
            EditLine {
                start: graphemes
                    .first()
                    .map_or(source.len(), |(bytes, _, _)| bytes.start),
                left,
                top: baseline - layout.ascent,
                bottom: baseline + layout.descent,
                graphemes: graphemes
                    .iter()
                    .zip(edges.windows(2))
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
    fn edit_edges(&self, boundaries: &[usize]) -> Vec<f64> {
        // A soft-wrap separator or hard break has no painted advance.
        let mut edges = vec![self.width; boundaries.len()];
        let mut leading = 0.;
        let mut glyph = 0;
        while let Some(first) = self.glyphs.get(glyph) {
            let next = glyph
                + self.glyphs[glyph..].partition_point(|g| g.cluster.start == first.cluster.start);
            let trailing = self.glyphs[next - 1].advance_end;
            let start = boundaries.partition_point(|&at| at < first.cluster.start);
            let end = boundaries.partition_point(|&at| at <= first.cluster.end);
            if start < end {
                let left_boundary = boundaries[start] == first.cluster.start;
                let right_boundary = boundaries[end - 1] == first.cluster.end;
                // A ligature can cover several editable graphemes. Interpolate
                // its internal boundaries while retaining the cluster's real
                // width. Combining marks inside one grapheme add no stops.
                let intervals =
                    end - start + 1 - usize::from(left_boundary) - usize::from(right_boundary);
                for (index, edge) in edges[start..end].iter_mut().enumerate() {
                    let progress = (index + usize::from(!left_boundary)) as f64 / intervals as f64;
                    *edge = leading + (trailing - leading) * progress;
                }
            }
            leading = trailing;
            glyph = next;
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
