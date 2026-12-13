use crate::xml::UnqualifiedAttributes;
use crate::{Context, fonts::Faces, graphics};
use icu_segmenter::{GraphemeClusterSegmenter, LineSegmenter};
use kurbo::{Affine, BezPath, Rect};
use roxmltree::Node;
use rustybuzz::{
    BufferFlags, Direction, Face, UnicodeBuffer,
    ttf_parser::{GlyphId, OutlineBuilder},
};
use std::{fmt::Write, ops::Range};
use unicode_script::{Script, UnicodeScript};

#[derive(Clone, Copy)]
struct Style {
    face: usize,
    request: usize,
    size: f64,
    ink: usize,
}

struct Request<'a, 'input> {
    family: String,
    weight: u16,
    owner: Node<'a, 'input>,
}

struct Run<'a, 'input> {
    end: usize,
    style: Style,
    owner: Node<'a, 'input>,
    source: Range<usize>,
    source_is_literal: bool,
}

#[derive(Default)]
struct Paragraph<'a, 'input> {
    copy: String,
    requests: Vec<Request<'a, 'input>>,
    runs: Vec<Run<'a, 'input>>,
    // Shape fill first, then overrides in preorder of their span owners.
    paints: Vec<String>,
}

impl<'a, 'input> Paragraph<'a, 'input> {
    fn append(&mut self, node: Node<'a, 'input>, text: &str, style: Style, source: Range<usize>) {
        if text.is_empty() {
            return;
        }
        self.copy.push_str(text);
        let source_is_literal = node.document().input_text().get(source.clone()) == Some(text);
        self.runs.push(Run {
            end: self.copy.len(),
            style,
            owner: node,
            source,
            source_is_literal,
        });
    }

    fn collect(
        &mut self,
        ctx: &mut Context,
        root: Node<'a, 'input>,
        faces: &Faces,
        paint: bool,
    ) -> Result<Style, String> {
        let (style, literal) = self.span(ctx, root, faces, None, paint)?;
        if literal {
            let mut stack = vec![(root, style, root.children())];
            while let Some((owner, inherited, children)) = stack.last_mut() {
                let Some(child) = children.next() else {
                    stack.pop();
                    continue;
                };
                if child.is_text() {
                    self.append(*owner, child.text().unwrap(), *inherited, child.range());
                } else if child.has_tag_name("span") {
                    let (style, literal) = self.span(ctx, child, faces, Some(*inherited), paint)?;
                    if literal {
                        stack.push((child, style, child.children()));
                    }
                }
            }
        }
        Ok(style)
    }

    // A sampled replacement consumes the entire literal run of a leaf.
    fn span(
        &mut self,
        ctx: &mut Context,
        node: Node<'a, 'input>,
        faces: &Faces,
        parent: Option<Style>,
        paint: bool,
    ) -> Result<(Style, bool), String> {
        let inherited = parent.map(|style| &self.requests[style.request]);
        let family = ctx.string(
            node,
            "font-family",
            inherited.map_or("", |r| r.family.as_str()),
        )?;
        if family.is_empty() {
            return Err(ctx.error(node, "font-family must be nonempty"));
        }
        let weight = ctx.string(
            node,
            "font-weight",
            &inherited.map_or(400, |r| r.weight).to_string(),
        )?;
        let weight: u16 = weight
            .parse()
            .ok()
            .filter(|w| (1..=1000).contains(w))
            .ok_or_else(|| ctx.error(node, "font-weight must be an integer from 1 to 1000"))?;
        let (request, face) = if let Some(parent) = parent
            && inherited.is_some_and(|r| r.family == family && r.weight == weight)
        {
            (parent.request, parent.face)
        } else {
            let face = if let Some(face) = faces.matching(&family, weight) {
                face
            } else {
                let Some(face) = faces.fallback(None, |_| true) else {
                    return Err(ctx.error(node, &format!(
                        "empty font environment for requested family {family:?} at weight {weight}"
                    )));
                };
                ctx.warn(
                    node,
                    &format!("missing font family {family:?} at weight {weight}"),
                );
                face
            };
            let request = self.requests.len();
            self.requests.push(Request {
                family,
                weight,
                owner: node,
            });
            (request, face)
        };
        let size = ctx.scalar(node, "font-size", parent.map_or(0., |s| s.size))?;
        if size <= 0. {
            return Err(ctx.error(node, "font-size must be positive"));
        }
        let mut ink = parent.map_or(0, |s| s.ink);
        if paint && let Some(fill) = node.children().find(|n| n.has_tag_name("fill")) {
            ink = self.paints.len();
            self.paints.push(graphics::fill(ctx, fill)?);
        }
        let style = Style {
            face,
            request,
            size,
            ink,
        };
        if !node.children().any(|n| n.has_tag_name("span"))
            && let Some((copy, source)) = ctx
                .sample
                .sampled_copy(node)
                .map_err(|e| ctx.error(node, &e))?
        {
            self.append(
                source,
                copy,
                style,
                source
                    .unqualified_attribute_node("value")
                    .unwrap()
                    .range_value(),
            );
            return Ok((style, false));
        }
        Ok((style, true))
    }

    fn run_at(&self, pos: usize) -> usize {
        self.runs.partition_point(|r| r.end <= pos)
    }

    fn source_ranges(&self, cluster: Range<usize>) -> String {
        let first = self.run_at(cluster.start);
        let last = self.run_at(cluster.end - 1);
        let mut start = self
            .runs
            .get(first.wrapping_sub(1))
            .map_or(0, |run| run.end);
        self.runs[first..=last]
            .iter()
            .map(|run| {
                let source = if run.source_is_literal {
                    let overlap = start.max(cluster.start)..run.end.min(cluster.end);
                    (run.source.start + overlap.start - start)
                        ..(run.source.start + overlap.end - start)
                } else {
                    run.source.clone()
                };
                start = run.end;
                format!("{}..{}", source.start, source.end)
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn clusters(&self, range: Range<usize>) -> Vec<Range<usize>> {
        let mut start = range.start;
        GraphemeClusterSegmenter::new()
            .segment_str(&self.copy[range.clone()])
            .skip(1)
            .map(|offset| {
                let end = range.start + offset;
                let cluster = start..end;
                start = end;
                cluster
            })
            .collect()
    }

    fn validate_clusters(&self, ctx: &Context) -> Result<(), String> {
        for cluster in self.clusters(0..self.copy.len()) {
            let first = self.run_at(cluster.start);
            let text = &self.copy[cluster.clone()];
            if self.script(cluster.clone()).is_some_and(|script| {
                let mut properties = UnicodeBuffer::new();
                properties.set_script(shaping_script(script));
                properties.guess_segment_properties();
                properties.direction() == Direction::RightToLeft
            }) || text.chars().any(|ch| {
                matches!(
                    ch,
                    '\u{061c}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
                )
            }) {
                return Err(ctx.error(
                    self.runs[first].owner,
                    "preview supports horizontal LTR text",
                ));
            }
            let style = self.runs[first].style;
            for run in &self.runs[first + 1..=self.run_at(cluster.end - 1)] {
                if run.style.face != style.face || run.style.size != style.size {
                    return Err(ctx.error(run.owner, &format!(
                        "a font or size change crosses grapheme cluster at sampled text bytes {}..{}",
                        cluster.start, cluster.end
                    )));
                }
            }
        }
        Ok(())
    }

    fn script(&self, cluster: Range<usize>) -> Option<Script> {
        self.copy[cluster]
            .chars()
            .map(|ch| ch.script())
            .find(|script| !matches!(script, Script::Common | Script::Inherited | Script::Unknown))
    }

    fn shape_run(
        &self,
        face: &Face,
        script: Script,
        clusters: &[Range<usize>],
        context: &Range<usize>,
    ) -> rustybuzz::GlyphBuffer {
        let mut buffer = UnicodeBuffer::new();
        for cluster in clusters {
            let offset = cluster.start as u32;
            for ch in self.copy[cluster.clone()].chars() {
                if ch == '\t' {
                    for _ in 0..4 {
                        buffer.add(' ', offset);
                    }
                } else {
                    buffer.add(ch, offset);
                }
            }
        }
        buffer.set_pre_context(&self.copy[context.start..clusters[0].start]);
        buffer.set_post_context(&self.copy[clusters.last().unwrap().end..context.end]);
        buffer.set_direction(Direction::LeftToRight);
        buffer.set_script(shaping_script(script));
        buffer.set_flags(BufferFlags::REMOVE_DEFAULT_IGNORABLES);
        buffer.set_language("und".parse().unwrap());
        rustybuzz::shape(face, &[], buffer)
    }

    fn shape(&self, faces: &Faces, range: Range<usize>) -> Line {
        let mut line = Line::default();
        let clusters = self.clusters(range);
        let mut current = clusters
            .iter()
            .find_map(|r| self.script(r.clone()))
            .unwrap_or(Script::Common);
        let scripts: Vec<_> = clusters
            .iter()
            .map(|r| {
                if let Some(script) = self.script(r.clone()) {
                    current = script;
                }
                current
            })
            .collect();
        let mut offset = 0;
        while offset < clusters.len() {
            let script = scripts[offset];
            let script_end = offset
                + scripts[offset..]
                    .iter()
                    .take_while(|&&s| s == script)
                    .count();
            let context = clusters[offset].start..clusters[script_end - 1].end;
            while offset < script_end {
                let primary = self.runs[self.run_at(clusters[offset].start)].style;
                let end = offset
                    + clusters[offset..script_end]
                        .iter()
                        .take_while(|r| {
                            let style = self.runs[self.run_at(r.start)].style;
                            style.face == primary.face && style.size == primary.size
                        })
                        .count();
                self.shape_item(
                    faces,
                    primary,
                    script,
                    context.clone(),
                    &clusters[offset..end],
                    &mut line,
                );
                offset = end;
            }
        }
        line
    }

    fn has_coverage(&self, face: &Face, shaped: &rustybuzz::GlyphBuffer, end: usize) -> bool {
        shaped_clusters(shaped, end).all(|(info, _, range)| {
            let id = GlyphId(info.glyph_id as u16);
            id.0 != 0
                && (self.copy[range].chars().all(char::is_whitespace)
                    || face.glyph_bounding_box(id).is_some()
                    || face.is_color_glyph(id)
                    || face.glyph_raster_image(id, u16::MAX).is_some()
                    || face.glyph_svg_image(id).is_some())
        })
    }

    fn shape_item(
        &self,
        faces: &Faces,
        primary: Style,
        script: Script,
        context: Range<usize>,
        clusters: &[Range<usize>],
        line: &mut Line,
    ) {
        let end = clusters.last().unwrap().end;
        let face = faces.get(primary.face).unwrap();
        let shaped = self.shape_run(face, script, clusters, &context);
        let missing: Vec<_> = shaped_clusters(&shaped, end)
            .filter(|(info, _, _)| info.glyph_id == 0)
            .map(|(_, _, range)| range)
            .collect();
        if missing.is_empty() {
            line.extend(&shaped, primary.face, face, primary.size, end);
            return;
        }
        line.used_fallback = true;
        let mut missing = missing.iter().peekable();
        let chosen: Vec<_> = clusters
            .iter()
            .map(|cluster| {
                while missing.peek().is_some_and(|r| r.end <= cluster.start) {
                    missing.next();
                }
                if missing.peek().is_none_or(|r| r.start >= cluster.end) {
                    return Some(primary.face);
                }
                faces.fallback(Some(primary.face), |face| {
                    let shaped =
                        self.shape_run(face, script, std::slice::from_ref(cluster), &context);
                    self.has_coverage(face, &shaped, cluster.end)
                })
            })
            .collect();
        let mut i = 0;
        for same_face in chosen.chunk_by(|a, b| a == b) {
            let group = &clusters[i..i + same_face.len()];
            if let Some(id) = same_face[0] {
                let end = group.last().unwrap().end;
                let face = faces.get(id).unwrap();
                let shaped = self.shape_run(face, script, group, &context);
                if (id == primary.face && shaped.glyph_infos().iter().all(|g| g.glyph_id != 0))
                    || self.has_coverage(face, &shaped, end)
                {
                    line.extend(&shaped, id, face, primary.size, end);
                } else {
                    // A face can cover each grapheme in isolation while substitutions in
                    // the combined run produce a missing glyph. Keep the isolated result.
                    for cluster in group {
                        let single =
                            self.shape_run(face, script, std::slice::from_ref(cluster), &context);
                        if (id == primary.face
                            && single.glyph_infos().iter().all(|g| g.glyph_id != 0))
                            || self.has_coverage(face, &single, cluster.end)
                        {
                            line.extend(&single, id, face, primary.size, cluster.end);
                        } else {
                            line.missing(cluster.clone(), primary.size);
                        }
                    }
                }
            } else {
                for cluster in group {
                    line.missing(cluster.clone(), primary.size);
                }
            }
            i += same_face.len();
        }
    }

    fn lines(&self, faces: &Faces, max_width: Option<f64>) -> Vec<Line> {
        let mut lines = Vec::new();
        let mut base = 0;
        let separators = self.copy.match_indices([
            '\n', '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}',
        ]);
        for (paragraph_end, separator) in separators.chain(std::iter::once((self.copy.len(), ""))) {
            if paragraph_end < base {
                continue; // The LF in a CRLF pair was already consumed.
            }
            let hard = &self.copy[base..paragraph_end];
            let whole = self.shape(faces, base..paragraph_end);
            if let Some(limit) = max_width.filter(|&w| whole.width > w) {
                let breaks: Vec<_> = LineSegmenter::new_dictionary(Default::default())
                    .segment_str(hard)
                    .filter(|&n| n > 0)
                    .map(|n| {
                        let trimmed = if n == hard.len() {
                            n
                        } else {
                            hard[..n].trim_end_matches([' ', '\t']).len()
                        };
                        (base + trimmed, base + n)
                    })
                    .collect();
                // Rustybuzz marks cluster boundaries where cutting can change the
                // shaping on either side. Otherwise widths with nonnegative advances
                // grow monotonically, so stop measuring once a candidate overflows.
                let monotone = !whole.used_fallback
                    && !whole.has_negative_advance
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
            base = paragraph_end + separator.len();
            if separator == "\r" && self.copy[base..].starts_with('\n') {
                base += 1;
            }
        }
        lines
    }
}

fn shaping_script(script: Script) -> rustybuzz::Script {
    script
        .short_name()
        .parse()
        .unwrap_or(rustybuzz::script::UNKNOWN)
}

fn shaped_clusters(
    shaped: &rustybuzz::GlyphBuffer,
    end: usize,
) -> impl Iterator<
    Item = (
        &rustybuzz::GlyphInfo,
        &rustybuzz::GlyphPosition,
        Range<usize>,
    ),
> {
    let mut start = 0;
    let infos = shaped.glyph_infos();
    shaped
        .glyph_infos()
        .chunk_by(|a, b| a.cluster == b.cluster)
        .flat_map(move |group| {
            let positions = &shaped.glyph_positions()[start..start + group.len()];
            start += group.len();
            let begin = group[0].cluster as usize;
            let end = infos.get(start).map_or(end, |next| next.cluster as usize);
            group
                .iter()
                .zip(positions)
                .map(move |(info, pos)| (info, pos, begin..end))
        })
}

struct Glyph {
    resolved: Option<(usize, GlyphId)>,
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
    used_fallback: bool,
}
impl Line {
    fn extend(
        &mut self,
        shaped: &rustybuzz::GlyphBuffer,
        face: usize,
        font: &Face,
        size: f64,
        end: usize,
    ) {
        let scale = size / f64::from(font.units_per_em());
        for (info, pos, cluster) in shaped_clusters(shaped, end) {
            self.glyphs.push(Glyph {
                resolved: Some((face, GlyphId(info.glyph_id as u16))),
                cluster,
                safe_break: !info.unsafe_to_break(),
                scale,
                x: self.width + f64::from(pos.x_offset) * scale,
                y: f64::from(pos.y_offset) * scale,
            });
            self.has_negative_advance |= pos.x_advance < 0;
            self.width += f64::from(pos.x_advance) * scale;
        }
    }

    fn missing(&mut self, cluster: Range<usize>, size: f64) {
        self.glyphs.push(Glyph {
            resolved: None,
            cluster,
            safe_break: false,
            scale: size / 1000.,
            x: self.width,
            y: 0.,
        });
        self.width += 0.6 * size;
    }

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
        .unqualified_attribute("inline-size")
        .map(|_| ctx.scalar(text, "inline-size", 0.))
        .transpose()?;
    if step <= 0. || width.is_some_and(|w| w <= 0.) {
        return Err(ctx.error(text, "line-height and inline-size must be positive"));
    }
    if width.is_none()
        && text.children().any(|n| {
            n.has_tag_name("animate")
                && n.unqualified_attribute("attributeName") == Some("inline-size")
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
    let faces = Faces::new(ctx.fonts);
    let root_style = paragraph.collect(ctx, text, &faces, paint)?;
    paragraph.validate_clusters(ctx)?;
    let mut positioned = Vec::new();
    let lines = paragraph.lines(&faces, width);
    let box_width = width.unwrap_or_else(|| lines.iter().map(|line| line.width).fold(0., f64::max));
    let face = faces.get(root_style.face).unwrap();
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
            let mut path = Path::default();
            let range = glyph.cluster.clone();
            let source = || {
                format!(
                    "sampled text bytes {}..{}, XML bytes {}",
                    range.start,
                    range.end,
                    paragraph.source_ranges(range.clone())
                )
            };
            let bounds = if let Some((id, glyph_id)) = glyph.resolved {
                let face = faces.get(id).unwrap();
                match face.outline_glyph(glyph_id, &mut path) {
                    Some(bounds) => bounds,
                    None if paragraph.copy[range.clone()]
                        .chars()
                        .all(char::is_whitespace) =>
                    {
                        continue;
                    }
                    None => {
                        return Err(ctx.error(
                            first.owner,
                            &format!("glyph has no usable monochrome outline at {}", source()),
                        ));
                    }
                }
            } else {
                let request = &paragraph.requests[style.request];
                ctx.warn(
                    first.owner,
                    &format!(
                        "missing glyph for {:?} at {}, requested family {:?} at weight {} ({})",
                        &paragraph.copy[glyph.cluster],
                        source(),
                        request.family,
                        request.weight,
                        ctx.error(request.owner, "font request")
                    ),
                );
                // A hollow mark has the same metrics in every font environment.
                path.move_to(50., 0.);
                path.line_to(550., 0.);
                path.line_to(550., 700.);
                path.line_to(50., 700.);
                path.close();
                path.move_to(100., 50.);
                path.line_to(100., 650.);
                path.line_to(500., 650.);
                path.line_to(500., 50.);
                path.close();
                rustybuzz::ttf_parser::Rect {
                    x_min: 50,
                    y_min: 0,
                    x_max: 550,
                    y_max: 700,
                }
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
    use crate::xml::UnqualifiedAttributes;
    use crate::{
        fonts::Fonts,
        render::{Address, preview},
    };

    const ARITHMETIC: &[u8] =
        include_bytes!("../../../conformance/attached-drawables/arithmetic.ttf");
    const REGULAR: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../fixtures/fonts/PT_Serif/PTSerif-Regular.ttf"
    );
    const BOLD: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../fixtures/fonts/PT_Serif/PTSerif-Bold.ttf"
    );

    fn title(copy: &str, width: u32) -> Result<String, String> {
        render_title(
            "PT Serif",
            copy,
            width,
            &crate::font_environment(&[], None, false)?,
        )
    }

    fn render_title(family: &str, copy: &str, width: u32, fonts: &Fonts) -> Result<String, String> {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("title.nothing");
        std::fs::write(&source, format!(r##"<scene width="320" height="200"><shape>
<text x="160" y="128" text-anchor="middle" font-family="{family}" font-size="24" inline-size="{width}" line-height="30">{copy}</text>
<fill><paint><solid color="#000000FF"/></paint></fill></shape></scene>"##)).unwrap();
        preview(
            &source,
            Address::Base,
            None,
            fonts,
            None,
            Default::default(),
        )
    }

    #[test]
    fn nested_spans_preserve_the_surrounding_copy() {
        let nested = format!("A{}B{}C", "<span>".repeat(8192), "</span>".repeat(8192));
        assert_eq!(title(&nested, 200).unwrap(), title("ABC", 200).unwrap());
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
                        .unqualified_attribute("transform")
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
    fn mandatory_breaks_match_an_authored_newline() {
        let reference = title("A\nB", 170).unwrap();
        for separator in ["&#xD;&#xA;", "&#xD;", "&#x85;", "&#x2028;", "&#x2029;"] {
            assert_eq!(title(&format!("A{separator}B"), 170).unwrap(), reference);
        }
    }

    #[test]
    fn painting_only_the_i_of_a_ligature_is_diagnosed_at_the_span() {
        let copy = r##"f<span>i<fill><paint><solid color="#FF0000FF"/></paint></fill></span>"##;
        let err = title(copy, 100).unwrap_err();
        assert!(err.contains("<span>") && err.contains("cluster"), "{err}");
    }
    #[test]
    fn fallback_keeps_the_combining_sequence_in_one_face() {
        let mut fonts =
            crate::font_environment(&[format!("PT Serif@400={REGULAR}")], None, true).unwrap();
        fonts
            .insert("Arithmetic".into(), 400, ARITHMETIC.to_vec())
            .unwrap();
        let fallback = render_title("Arithmetic", "AA<span>\u{301}</span>A", 100, &fonts).unwrap();
        let explicit = render_title(
            "Arithmetic",
            "A<span font-family=\"PT Serif\">A\u{301}</span>A",
            100,
            &fonts,
        )
        .unwrap();
        assert_eq!(fallback, explicit);

        let split = render_title(
            "Arithmetic",
            "AA<span font-family=\"PT Serif\">\u{301}</span>A",
            100,
            &fonts,
        )
        .unwrap_err();
        assert!(
            split.contains("<span>") && split.contains("crosses grapheme cluster"),
            "{split}"
        );
    }

    #[test]
    fn substitute_family_does_not_replace_the_inherited_request() {
        let fonts = crate::font_environment(
            &[
                format!("PT Serif@400={REGULAR}"),
                format!("PT Serif@700={BOLD}"),
            ],
            None,
            true,
        )
        .unwrap();
        let substituted = render_title(
            "Missing",
            "AA<span font-weight=\"700\">AA</span>",
            170,
            &fonts,
        )
        .unwrap();
        let regular = render_title("PT Serif", "AAAA", 170, &fonts).unwrap();
        let bold = render_title(
            "PT Serif",
            "AA<span font-weight=\"700\">AA</span>",
            170,
            &fonts,
        )
        .unwrap();
        assert_eq!(substituted, regular);
        assert_ne!(substituted, bold);
    }

    #[test]
    fn mixed_rtl_text_has_an_explicit_preview_diagnostic() {
        let err = title("Latin עברית", 170).unwrap_err();
        assert!(err.contains("horizontal LTR"), "{err}");
    }
}
