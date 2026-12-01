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
    Paragraph::default().collect(ctx, node, None, false)?;
    Ok(())
}

impl<'fonts, 'a, 'input> Paragraph<'fonts, 'a, 'input> {
    fn collect(
        &mut self,
        ctx: &PictureContext<'fonts>,
        node: Element<'a, 'input>,
        parent: Option<&Style<'fonts>>,
        appearance: bool,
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
                    self.collect(ctx, content, Some(&style), appearance)?;
                }
            }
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
        let mut line = Line::default();
        let mut start = range.start;
        while start < range.end {
            let run = self.run_at(start);
            let first = &self.runs[run];
            let style = &first.style;
            let mut last = run;
            while self.runs[last].end < range.end {
                let next = &self.runs[last + 1].style;
                if !std::ptr::eq(next.binding, style.binding) || next.size != style.size {
                    break;
                }
                last += 1;
            }
            let end = self.runs[last].end.min(range.end);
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
                line.glyphs.push(Glyph {
                    id: GlyphId(info.glyph_id as u16),
                    cluster: cluster_start..cluster_end,
                    safe_break: !info.unsafe_to_break(),
                    scale,
                    x: line.width + f64::from(pos.x_offset) * scale,
                    y: f64::from(pos.y_offset) * scale,
                });
                line.has_negative_advance |= pos.x_advance < 0;
                line.width += f64::from(pos.x_advance) * scale;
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
                    lines.push(line);
                    base = breaks[last].1;
                    first = last + 1;
                }
            } else {
                lines.push(whole);
            }
            base = paragraph_end + 1;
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
}

#[derive(Default)]
struct Line {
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

pub(super) fn geometry<'a, 'input>(
    ctx: &PictureContext<'_>,
    node: Element<'a, 'input>,
    appearance: bool,
) -> Result<TextGeometry<'a, 'input>> {
    let mut paragraph = Paragraph::default();
    let shape = node.parent_element().context("text needs a shape owner")?;
    paragraph.fills.push(child(shape, "fill"));
    let style = paragraph.collect(ctx, node, None, appearance)?;

    ensure!(
        ctx.string(node, "direction", "ltr")? == "ltr"
            && paragraph
                .copy
                .chars()
                .all(|c| c.is_ascii()
                    || matches!(c, '\u{00a0}'..='\u{024f}' | '\u{0300}'..='\u{036f}')),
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

    use unicode_segmentation::UnicodeSegmentation;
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
    let last_baseline = y + (lines.len() - 1) as f64 * step;
    let bounds = Rect::new(
        finite_scalar(left)?,
        finite_scalar(y - f64::from(metrics.ascender) * units)?,
        finite_scalar(left + box_width)?,
        finite_scalar(last_baseline - f64::from(metrics.descender) * units)?,
    );
    let mut path = Path::new();
    let mut ink = vec![Path::new(); paragraph.fills.len()];
    for (i, line) in lines.into_iter().enumerate() {
        let left = x - line.width * anchor;
        let baseline = y + i as f64 * step;
        finite_scalar(left)?;
        finite_scalar(baseline)?;
        for glyph in line.glyphs {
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
                glyph.id != GlyphId(0),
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
                    source.chars().all(char::is_whitespace),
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
        .zip(paragraph.fills)
        .filter_map(|(region, node)| node.map(|node| (region, node)))
        .collect();
    Ok(TextGeometry {
        path,
        fills,
        bounds,
    })
}

fn union(a: &Path, b: &Path) -> Result<Path> {
    if a.is_empty() {
        return Ok(b.clone());
    }
    a.op(b, PathOp::Union)
        .context("could not combine positioned glyphs")
}
