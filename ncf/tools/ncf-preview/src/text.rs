use crate::{Context, graphics};
use icu_segmenter::LineSegmenter;
use kurbo::{Affine, BezPath, Rect};
use roxmltree::Node;
use rustybuzz::{
    Direction, Face, UnicodeBuffer,
    ttf_parser::{GlyphId, OutlineBuilder},
};
use std::{fmt::Write, ops::Range};

#[derive(Default)]
pub(crate) struct Fonts {
    entries: Vec<(String, u16, Vec<u8>)>,
}

impl Fonts {
    pub(crate) fn insert(
        &mut self,
        family: String,
        weight: u16,
        bytes: Vec<u8>,
    ) -> Result<(), String> {
        if family.is_empty() || !(1..=1000).contains(&weight) {
            return Err("a font binding needs a family and a weight from 1 to 1000".into());
        }
        if self.lookup(&family, weight).is_some() {
            return Err(format!("duplicate binding for {family} at weight {weight}"));
        }
        let face = Face::from_slice(&bytes, 0)
            .ok_or_else(|| format!("invalid font for {family} at weight {weight}"))?;
        if face.is_variable() || bytes.starts_with(b"ttcf") {
            return Err(format!(
                "{family} at weight {weight}: preview requires a single static font face"
            ));
        }
        self.entries.push((family, weight, bytes));
        Ok(())
    }

    fn lookup(&self, family: &str, weight: u16) -> Option<usize> {
        self.entries
            .iter()
            .position(|(f, w, _)| f == family && *w == weight)
    }
}

#[derive(Clone, Copy)]
struct Style {
    face: usize,
    size: f64,
    ink: usize,
}

struct Run<'a, 'input> {
    end: usize,
    style: Style,
    owner: Node<'a, 'input>,
}

#[derive(Default)]
struct Paragraph<'a, 'input> {
    copy: String,
    runs: Vec<Run<'a, 'input>>,
    // Shape fill first, then overrides in preorder of their span owners.
    paints: Vec<String>,
}

impl<'a, 'input> Paragraph<'a, 'input> {
    fn append(
        &mut self,
        ctx: &Context,
        node: Node<'a, 'input>,
        text: &str,
        style: Style,
    ) -> Result<(), String> {
        if text.is_empty() {
            return Ok(());
        }
        for ch in text.chars() {
            match ch {
                '\t' => self.copy.push_str("    "),
                '\n' | ' '..='~' => self.copy.push(ch),
                _ => {
                    return Err(ctx.error(
                        node,
                        "preview supports printable ASCII, tab and LF for horizontal text",
                    ));
                }
            }
        }
        self.runs.push(Run {
            end: self.copy.len(),
            style,
            owner: node,
        });
        Ok(())
    }

    fn collect(
        &mut self,
        ctx: &mut Context,
        node: Node<'a, 'input>,
        parent: Option<Style>,
        paint: bool,
    ) -> Result<Style, String> {
        let inherited = parent.map(|s| &ctx.fonts.entries[s.face]);
        let family = ctx.string(node, "font-family", inherited.map_or("", |e| e.0.as_str()))?;
        let weight = ctx.string(
            node,
            "font-weight",
            &inherited.map_or(400, |e| e.1).to_string(),
        )?;
        let weight: u16 = weight
            .parse()
            .ok()
            .filter(|w| (1..=1000).contains(w))
            .ok_or_else(|| ctx.error(node, "font-weight must be an integer from 1 to 1000"))?;
        let face = ctx.fonts.lookup(&family, weight).ok_or_else(|| {
            ctx.error(
                node,
                &format!("missing font binding for {family} at weight {weight}"),
            )
        })?;
        let size = ctx.scalar(node, "font-size", parent.map_or(0., |s| s.size))?;
        if size <= 0. {
            return Err(ctx.error(node, "font-size must be positive"));
        }
        let mut ink = parent.map_or(0, |s| s.ink);
        if paint && let Some(fill) = node.children().find(|n| n.has_tag_name("fill")) {
            ink = self.paints.len();
            self.paints.push(graphics::fill(ctx, fill)?);
        }
        let style = Style { face, size, ink };
        if !node.children().any(|n| n.has_tag_name("span")) {
            let base: String = node
                .children()
                .filter(Node::is_text)
                .filter_map(|n| n.text())
                .collect();
            let sampled = ctx.string(node, "value", &base)?;
            self.append(ctx, node, &sampled, style)?;
            return Ok(style);
        }
        for child in node.children() {
            if child.is_text() {
                self.append(ctx, node, child.text().unwrap(), style)?;
            } else if child.has_tag_name("span") {
                self.collect(ctx, child, Some(style), paint)?;
            }
        }
        Ok(style)
    }

    fn run_at(&self, pos: usize) -> usize {
        self.runs.partition_point(|r| r.end <= pos)
    }

    fn shape(&self, faces: &[Face], range: Range<usize>) -> Line {
        let mut line = Line::default();
        let mut start = range.start;
        while start < range.end {
            let run = self.run_at(start);
            let style = self.runs[run].style;
            // A paint boundary (including an unpainted run) cannot break shaping.
            let mut last = run;
            while self.runs[last].end < range.end {
                let next = self.runs[last + 1].style;
                if next.face != style.face || next.size != style.size {
                    break;
                }
                last += 1;
            }
            let end = self.runs[last].end.min(range.end);
            let face = &faces[style.face];
            let scale = style.size / f64::from(face.units_per_em());
            let mut buffer = UnicodeBuffer::new();
            buffer.push_str(&self.copy[start..end]);
            buffer.set_direction(Direction::LeftToRight);
            buffer.set_script(rustybuzz::script::LATIN);
            buffer.set_language("und".parse().unwrap());
            let glyphs = rustybuzz::shape(face, &[], buffer);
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
        line
    }

    fn lines(&self, faces: &[Face], max_width: Option<f64>) -> Vec<Line> {
        let mut lines = Vec::new();
        let mut base = 0;
        for hard in self.copy.split('\n') {
            let paragraph_end = base + hard.len();
            let whole = self.shape(faces, base..paragraph_end);
            if let Some(limit) = max_width.filter(|&w| whole.width > w) {
                let breaks: Vec<_> = LineSegmenter::new_dictionary(Default::default())
                    .segment_str(hard)
                    .filter(|&n| n > 0)
                    .map(|n| {
                        let trimmed = if n == hard.len() {
                            n
                        } else {
                            hard[..n].trim_end_matches(' ').len()
                        };
                        (base + trimmed, base + n)
                    })
                    .collect();
                // Rustybuzz marks cluster boundaries where cutting can change the
                // shaping on either side. Otherwise widths with nonnegative advances
                // grow monotonically, so stop measuring once a candidate overflows.
                let monotone = !whole.has_negative_advance
                    && breaks.iter().all(|&(end, next)| {
                        whole.safe_cut(end, paragraph_end) && whole.safe_cut(next, paragraph_end)
                    });
                let mut first = 0;
                while first < breaks.len() {
                    let mut last = first;
                    let mut line = self.shape(faces, base..breaks[first].0);
                    for (candidate, &(end, _)) in breaks.iter().enumerate().skip(first + 1) {
                        let measured = self.shape(faces, base..end);
                        if measured.width <= limit {
                            last = candidate;
                            line = measured;
                        } else if monotone {
                            break;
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
        lines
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
    fn safe_cut(&self, at: usize, paragraph_end: usize) -> bool {
        if at == paragraph_end {
            return true;
        }
        let index = self.glyphs.partition_point(|g| g.cluster.start < at);
        self.glyphs
            .get(index)
            .is_some_and(|g| g.cluster.start == at && g.safe_break)
    }
}

#[derive(Default)]
struct Path(BezPath);
impl OutlineBuilder for Path {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to((f64::from(x), f64::from(y)));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to((f64::from(x), f64::from(y)));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0
            .quad_to((f64::from(x1), f64::from(y1)), (f64::from(x), f64::from(y)));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.curve_to(
            (f64::from(x1), f64::from(y1)),
            (f64::from(x2), f64::from(y2)),
            (f64::from(x), f64::from(y)),
        );
    }
    fn close(&mut self) {
        self.0.close_path();
    }
}

struct Ink {
    outlines: String,
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Ink {
    fn new() -> Self {
        Self {
            outlines: String::new(),
            left: f64::INFINITY,
            top: f64::INFINITY,
            right: f64::NEG_INFINITY,
            bottom: f64::NEG_INFINITY,
        }
    }
}

struct PositionedGlyph {
    path: BezPath,
    ink: usize,
    x: f64,
    y: f64,
    scale: f64,
    bounds: rustybuzz::ttf_parser::Rect,
}

#[derive(Default)]
struct Layout {
    glyphs: Vec<PositionedGlyph>,
    bounds: Rect,
    paints: Vec<String>,
}

fn layout(ctx: &mut Context, text: Node, paint: bool) -> Result<Layout, String> {
    let anchor = ctx.string(text, "text-anchor", "start")?;
    let alignment = match anchor.as_str() {
        "start" => 0.,
        "middle" => 0.5,
        "end" => 1.,
        _ => return Err(ctx.error(text, "unknown text-anchor")),
    };
    if ctx.string(text, "direction", "ltr")? != "ltr" {
        return Err(ctx.error(text, "preview supports horizontal LTR text"));
    }
    let x = ctx.scalar(text, "x", 0.)?;
    let y = ctx.scalar(text, "y", 0.)?;
    let size = ctx.required(text, "font-size")?;
    let step = ctx.scalar(text, "line-height", 1.2 * size)?;
    let width = text
        .attribute("inline-size")
        .map(|_| ctx.scalar(text, "inline-size", 0.))
        .transpose()?;
    if step <= 0. || width.is_some_and(|w| w <= 0.) {
        return Err(ctx.error(text, "line-height and inline-size must be positive"));
    }
    if width.is_none()
        && text.children().any(|n| {
            n.has_tag_name("animate") && n.attribute("attributeName") == Some("inline-size")
        })
    {
        return Err(ctx.error(text, "animated inline-size requires an authored width"));
    }

    let mut paragraph = Paragraph::default();
    if paint {
        let shape = text.parent_element().unwrap();
        let base_fill = shape.children().find(|n| n.has_tag_name("fill"));
        paragraph.paints.push(match base_fill {
            Some(fill) => graphics::fill(ctx, fill)?,
            None => "fill=\"none\"".to_string(),
        });
    }
    let root_style = paragraph.collect(ctx, text, None, paint)?;
    let faces: Vec<_> = ctx
        .fonts
        .entries
        .iter()
        .map(|e| Face::from_slice(&e.2, 0).unwrap())
        .collect();
    let mut positioned = Vec::new();
    let lines = paragraph.lines(&faces, width);
    let box_width = width.unwrap_or_else(|| lines.iter().map(|line| line.width).fold(0., f64::max));
    let face = &faces[root_style.face];
    let units = size / f64::from(face.units_per_em());
    let metrics = face.tables().hhea;
    let left = x - box_width * alignment;
    let last_baseline = y + (lines.len() - 1) as f64 * step;
    let bounds = Rect::new(
        left,
        y - f64::from(metrics.ascender) * units,
        left + box_width,
        last_baseline - f64::from(metrics.descender) * units,
    );
    for (line_number, line) in lines.into_iter().enumerate() {
        let left = x - line.width * alignment;
        let baseline = y + line_number as f64 * step;
        if !left.is_finite() || !baseline.is_finite() {
            return Err(ctx.error(
                text,
                "resolved text position exceeds the finite coordinate range",
            ));
        }
        for glyph in line.glyphs {
            let run = paragraph.run_at(glyph.cluster.start);
            let first = &paragraph.runs[run];
            let style = first.style;
            if paint {
                for covered in &paragraph.runs[run + 1..=paragraph.run_at(glyph.cluster.end - 1)] {
                    if covered.style.ink != style.ink {
                        return Err(ctx.error(
                            covered.owner,
                            "a shaped glyph cluster crosses a span fill boundary",
                        ));
                    }
                }
            }
            let face = &faces[style.face];
            if glyph.id.0 == 0 {
                return Err(ctx.error(
                    first.owner,
                    &format!("missing glyph for {:?}", &paragraph.copy[glyph.cluster]),
                ));
            }
            let mut path = Path::default();
            let Some(bounds) = face.outline_glyph(glyph.id, &mut path) else {
                if paragraph.copy[glyph.cluster].bytes().all(|b| b == b' ') {
                    continue;
                }
                return Err(ctx.error(first.owner, "glyph has no usable monochrome outline"));
            };
            positioned.push(PositionedGlyph {
                path: path.0,
                ink: style.ink,
                x: left + glyph.x,
                y: baseline - glyph.y,
                scale: glyph.scale,
                bounds,
            });
        }
    }
    Ok(Layout {
        glyphs: positioned,
        bounds,
        paints: paragraph.paints,
    })
}

pub(crate) fn attachment_bounds(ctx: &mut Context, text: Node) -> Result<Rect, String> {
    Ok(layout(ctx, text, false)?.bounds)
}

pub(crate) fn glyph_geometry(ctx: &mut Context, text: Node) -> Result<Vec<BezPath>, String> {
    layout(ctx, text, false)?
        .glyphs
        .into_iter()
        .map(|glyph| {
            let PositionedGlyph {
                path, x, y, scale, ..
            } = glyph;
            let path = Affine::new([scale, 0.0, 0.0, -scale, x, y]) * path;
            if path.is_finite() {
                Ok(path)
            } else {
                Err(ctx.error(
                    text,
                    "resolved glyph bounds exceed the finite coordinate range",
                ))
            }
        })
        .collect()
}

pub(crate) fn render(ctx: &mut Context, text: Node) -> Result<String, String> {
    let shape = text.parent_element().unwrap();
    if shape.children().any(|n| n.has_tag_name("stroke")) {
        return Err(ctx.error(shape, "text strokes are outside the preview profile"));
    }
    let Layout { glyphs, paints, .. } = layout(ctx, text, true)?;
    let mut inks: Vec<_> = paints.iter().map(|_| Ink::new()).collect();
    for glyph in glyphs {
        let PositionedGlyph {
            path,
            ink,
            x: gx,
            y: gy,
            scale,
            bounds,
        } = glyph;
        let ink = &mut inks[ink];
        write!(
            ink.outlines,
            r#"<path transform="matrix({scale} 0 0 -{scale} {gx} {gy})" d="{}"/>"#,
            path.to_svg()
        )
        .unwrap();
        ink.left = ink.left.min(gx + f64::from(bounds.x_min) * scale);
        ink.top = ink.top.min(gy - f64::from(bounds.y_max) * scale);
        ink.right = ink.right.max(gx + f64::from(bounds.x_max) * scale);
        ink.bottom = ink.bottom.max(gy - f64::from(bounds.y_min) * scale);
    }
    let mut svg = String::new();
    for (ink, paint) in inks.into_iter().zip(paints) {
        if ink.outlines.is_empty() {
            continue;
        }
        let id = ctx.id();
        // Let the union of glyph outlines supply the antialiased edge once.
        // A paint rectangle ending on that edge could reduce its coverage twice.
        let width = ink.right - ink.left;
        let height = ink.bottom - ink.top;
        let pad = width.max(height).max(1.);
        let rect = [
            ink.left - pad,
            ink.top - pad,
            width + 2. * pad,
            height + 2. * pad,
        ];
        if !rect.iter().all(|v| v.is_finite()) {
            return Err(ctx.error(
                text,
                "resolved glyph bounds exceed the finite coordinate range",
            ));
        }
        write!(
            svg,
            r#"<defs><clipPath id="{id}" clipPathUnits="userSpaceOnUse">{}</clipPath></defs>"#,
            ink.outlines
        )
        .unwrap();
        write!(
            svg,
            r#"<rect x="{}" y="{}" width="{}" height="{}" {paint} clip-path="url(#{id})"/>"#,
            rect[0], rect[1], rect[2], rect[3]
        )
        .unwrap();
    }
    Ok(svg)
}

#[cfg(test)]
mod tests {
    use crate::render::{Address, preview};

    fn title(copy: &str, width: u32) -> Result<String, String> {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("title.nothing");
        std::fs::write(&source, format!(r##"<scene width="320" height="200"><shape>
<text x="160" y="128" text-anchor="middle" font-family="PT Serif" font-size="24" inline-size="{width}" line-height="30">{copy}</text>
<fill><paint><solid color="#000000FF"/></paint></fill></shape></scene>"##)).unwrap();
        preview(
            &source,
            Address::Base,
            None,
            &crate::font_environment(&[], None)?,
            None,
            Default::default(),
        )
    }

    #[test]
    fn wrapped_caption_keeps_shaped_line_advances_and_anchors() {
        let copy = r#"Status <span font-weight="700">WAIT</span>."#;
        // Advances from the regular and bold PT Serif fixtures at 24 units.
        for (width, starts) in [
            (288, vec![(128., 87.844)]),
            (90, vec![(128., 126.52), (158., 124.24)]),
        ] {
            let svg = title(copy, width).unwrap();
            let doc = roxmltree::Document::parse(&svg).unwrap();
            let origins: Vec<_> = doc
                .descendants()
                .filter(|n| n.has_tag_name(("http://www.w3.org/2000/svg", "path")))
                .map(|n| {
                    let m: Vec<f64> = n
                        .attribute("transform")
                        .unwrap()
                        .trim_start_matches("matrix(")
                        .trim_end_matches(')')
                        .split_whitespace()
                        .map(|s| s.parse().unwrap())
                        .collect();
                    (m[4], m[5])
                })
                .collect();
            assert_eq!(origins.len(), 11);
            for &(y, x) in &starts {
                let left = origins
                    .iter()
                    .filter(|p| p.1 == y)
                    .map(|p| p.0)
                    .fold(f64::INFINITY, f64::min);
                assert!(
                    (left - x).abs() < 1e-8,
                    "width {width}, baseline {y}, first glyph {left}"
                );
            }
            assert!(
                origins
                    .iter()
                    .all(|p| starts.iter().any(|(y, _)| p.1 == *y))
            );
        }
    }

    #[test]
    fn painting_only_the_i_of_a_ligature_is_diagnosed_at_the_span() {
        let copy = r##"f<span>i<fill><paint><solid color="#FF0000FF"/></paint></fill></span>"##;
        let err = title(copy, 100).unwrap_err();
        assert!(err.contains("<span>") && err.contains("cluster"), "{err}");
    }
}
