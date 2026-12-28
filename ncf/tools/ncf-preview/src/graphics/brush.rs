//! Brushed strokes: artwork laid along each piece of contour a stroke keeps.
//!
//! Stretch normally fits the artwork to each trimmed piece. Progressive
//! stretch and scatter keep the original contour and select ink by distance.
//! The stroke's paint covers one filled outline for SVG ink or one
//! combined mask for tonal artwork.
mod fit;
mod tone;
use super::{Contour, Result, boolean, path, trim, value};
use crate::Context;
use crate::scatter::{self, Pattern, Variation};
use crate::xml::UnqualifiedAttributes;
pub(super) use fit::unbrushed;
use fit::{Fit, Profile, slice};
use kurbo::{Affine, BezPath, ParamCurve, ParamCurveArclen, PathEl, PathSeg, Point, Shape, Vec2};
use linesweeper::{BinaryOp, FillRule, binary_op, topology::Topology};
use roxmltree::Node;
use std::{f64::consts::PI, fmt::Write};
use tone::Overlap;

/// Longest edge, in local units, that a fitted outline may keep straight.
const STEP: f64 = 0.5;
/// Smallest turn, in radians, that counts as a corner of the contour.
const CORNER: f64 = 0.01;
/// Farthest, in local units, that a fitted arc may stray from its chord.
const CHORD: f64 = 0.01;
/// Share of the half width a bend's radius may fall to before the fit
/// checks for folded artwork.
const TIGHT: f64 = 0.9;
/// Most copies one scattered piece may place.
const COPIES: usize = 65_536;
/// Most points the preview builds for one brushed stroke: fitted outline
/// points, sections and the points of every scattered copy.
const POINTS: f64 = 16_777_216.0;
/// Most outline points the preview clips for one brushed stroke, counted
/// once for each run between corners that its outline is cut to.
const CLIPS: f64 = 4_294_967_296.0;
/// What the preview reports for a stroke beyond either limit.
const TOO_MANY: &str = "a brushed stroke needs too many points for the preview";
/// Share of a slab over which a fold that ends at once leaves the artwork.
const RAMP: f64 = 1e-3;

const SVG: &str = "http://www.w3.org/2000/svg";

type Polygon = Vec<Point>;
type Reading<T> = std::result::Result<T, String>;

/// Brush artwork read as geometry. Its length runs along +x from zero and
/// its height is centered on half its height. The stroke's paint stack
/// supplies color.
pub(super) struct Art {
    width: f64,
    height: f64,
    /// Contours of the ink that do not cross, clipped to the artwork box,
    /// and whether each one bounds ink or a hole.
    contours: Vec<(BezPath, bool)>,
}

/// The points and clips one brushed stroke has spent, against `POINTS` and
/// `CLIPS`.
#[derive(Default)]
struct Budget {
    points: f64,
    clips: f64,
}

impl Budget {
    /// Whether the stroke can still build this many points. A count that
    /// is not a number passes no test.
    fn afford(&self, points: f64) -> Reading<()> {
        if self.points + points <= POINTS {
            Ok(())
        } else {
            Err(TOO_MANY.into())
        }
    }

    fn spend(&mut self, points: f64, clips: f64) -> Reading<()> {
        self.points += points;
        self.clips += clips;
        if self.points <= POINTS && self.clips <= CLIPS {
            Ok(())
        } else {
            Err(TOO_MANY.into())
        }
    }
}

/// SVG presentation that a path takes from itself or its groups.
#[derive(Clone, Copy)]
struct Presentation {
    filled: bool,
    stroked: bool,
    evenodd: bool,
}

impl Art {
    /// Read the filled paths of an SVG document with an explicit size.
    pub(super) fn parse(source: &str) -> Reading<Self> {
        let doc = roxmltree::Document::parse(source).map_err(|error| {
            format!("brush artwork must be well-formed XML without a document type: {error}")
        })?;
        if doc.descendants().any(|node| node.is_pi()) {
            return Err("brush artwork cannot carry a processing instruction".into());
        }
        let root = doc.root_element();
        if !root.has_tag_name((SVG, "svg")) {
            return Err("brush artwork is an SVG document".into());
        }
        let dimension = |name: &str| -> Reading<f64> {
            root.unqualified_attribute(name)
                .ok_or_else(|| format!("brush artwork needs an explicit {name}"))?
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite() && *value > 0.0)
                .ok_or_else(|| format!("brush artwork {name} must be a positive number"))
        };
        let (width, height) = (dimension("width")?, dimension("height")?);
        if let Some(view) = root.unqualified_attribute("viewBox") {
            let numbers = view
                .split(|c: char| c == ',' || c.is_ascii_whitespace())
                .filter(|part| !part.is_empty())
                .map(str::parse::<f64>)
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(|_| "brush artwork viewBox must be 0 0 width height")?;
            if numbers != [0.0, 0.0, width, height] {
                return Err("brush artwork viewBox must be 0 0 width height".into());
            }
        }
        let mut ink = BezPath::new();
        let presentation = Presentation {
            filled: true,
            stroked: false,
            evenodd: false,
        };
        read_ink(root, presentation, &mut ink)?;
        let mut contours = Vec::new();
        if !ink.is_empty() {
            let frame = kurbo::Rect::new(0.0, 0.0, width, height).to_path(0.0);
            let clipped = binary_op(&ink, &frame, FillRule::NonZero, BinaryOp::Intersection)
                .map_err(|error| format!("could not resolve brush artwork: {error}"))?;
            contours.extend(
                clipped
                    .contours()
                    .map(|contour| (contour.path.clone(), contour.outer)),
            );
        }
        Ok(Self {
            width,
            height,
            contours,
        })
    }

    /// Before the ink is flattened at `scale`: the fewest points it takes
    /// with edges cut every STEP local units, and about how many its curves
    /// take within CHORD local units without cutting. Each counts a
    /// segment's chord, which is never longer than the segment.
    fn estimate(&self, scale: f64) -> (f64, f64) {
        let (mut cut, mut curved) = (0.0, 0.0);
        for (contour, _) in &self.contours {
            for segment in contour.segments() {
                let chord = segment.start().distance(segment.end());
                cut += 1.0 + chord * scale / STEP;
                curved += 1.0;
                if !matches!(segment, PathSeg::Line(_)) {
                    curved += (chord * scale / CHORD).sqrt();
                }
            }
        }
        (cut, curved)
    }

    /// Closed polygons of the ink. Curves stay within `tolerance` of their
    /// chords, and no edge is longer than a given `stride`. Inked regions
    /// run clockwise on a y-down canvas and holes run the other way.
    fn polygons(&self, tolerance: f64, stride: Option<f64>) -> Vec<Polygon> {
        let mut polygons = Vec::new();
        for (contour, outer) in &self.contours {
            let mut corners: Polygon = Vec::new();
            kurbo::flatten(contour.iter(), tolerance, |element| {
                if let PathEl::MoveTo(point) | PathEl::LineTo(point) = element {
                    corners.push(point);
                }
            });
            if corners.len() > 1 && corners.first() == corners.last() {
                corners.pop();
            }
            let mut points: Polygon = Vec::new();
            for (index, &from) in corners.iter().enumerate() {
                let to = corners[(index + 1) % corners.len()];
                let pieces = stride.map_or(1, |stride| {
                    ((to - from).hypot() / stride).ceil().max(1.0) as usize
                });
                points.extend((0..pieces).map(|piece| from.lerp(to, piece as f64 / pieces as f64)));
            }
            if points.len() < 3 {
                continue;
            }
            if (area(&points) > 0.0) != *outer {
                points.reverse();
            }
            polygons.push(points);
        }
        polygons
    }
}

/// Collect the union of the filled paths under an artwork element.
///
/// A brush reads where the artwork is filled. Anything that would move,
/// hide or shade that ink is reported.
fn read_ink(root: Node<'_, '_>, defaults: Presentation, ink: &mut BezPath) -> Reading<()> {
    // Keep one child iterator and inherited style per open element. SVG
    // groups may nest to any depth, independent of the thread's stack.
    let mut stack = vec![(root, root.children(), read_presentation(root, defaults)?)];
    while let Some((node, children, style)) = stack.last_mut() {
        let Some(child) = children.find(Node::is_element) else {
            if node.has_tag_name("path") {
                read_path(*node, *style, ink)?;
            }
            stack.pop();
            continue;
        };
        let name = child.tag_name().name();
        let known = child.tag_name().namespace() == Some(SVG);
        match name {
            "title" | "desc" | "metadata" if known => (),
            "g" | "path" if known && !node.has_tag_name("path") => {
                let inherited = read_presentation(child, *style)?;
                stack.push((child, child.children(), inherited));
            }
            _ => return Err(format!("unsupported brush artwork element <{name}>")),
        }
    }
    Ok(())
}

fn read_presentation(node: Node<'_, '_>, mut presentation: Presentation) -> Reading<Presentation> {
    let tag = node.tag_name().name();
    for name in [
        "transform",
        "style",
        "clip-path",
        "mask",
        "filter",
        "display",
        "visibility",
    ] {
        if node.unqualified_attribute(name).is_some() {
            return Err(format!("brush artwork cannot use {name} on <{tag}>"));
        }
    }
    for name in ["opacity", "fill-opacity"] {
        if let Some(value) = node.unqualified_attribute(name)
            && !value.trim().parse::<f64>().is_ok_and(|value| value >= 1.0)
        {
            return Err(format!(
                "brush artwork needs opaque ink, found {name} on <{tag}>"
            ));
        }
    }
    if let Some(fill) = node.unqualified_attribute("fill").map(str::trim) {
        if fill.starts_with("url(") {
            return Err("brush artwork cannot fill with a paint server".into());
        }
        presentation.filled = fill != "none";
    }
    if let Some(stroke) = node.unqualified_attribute("stroke").map(str::trim) {
        presentation.stroked = stroke != "none";
    }
    match node.unqualified_attribute("fill-rule").map(str::trim) {
        None => {}
        Some("nonzero") => presentation.evenodd = false,
        Some("evenodd") => presentation.evenodd = true,
        Some(other) => return Err(format!("unknown brush artwork fill-rule {other}")),
    }
    Ok(presentation)
}

fn read_path(node: Node<'_, '_>, presentation: Presentation, ink: &mut BezPath) -> Reading<()> {
    if presentation.stroked {
        return Err("brush artwork is read from fills, found a stroked path".into());
    }
    if !presentation.filled {
        return Ok(());
    }
    let data = node
        .unqualified_attribute("d")
        .ok_or("brush artwork path needs d")?;
    let outline = path::curve(data).map_err(|error| format!("brush artwork path: {error}"))?;
    let region = interior(&outline, presentation.evenodd)?;
    *ink = boolean::combine(ink, &region, BinaryOp::Union)
        .map_err(|error| format!("could not resolve brush artwork: {error}"))?;
    Ok(())
}

/// The filled region of one artwork path as contours that do not cross.
/// Filling closes every open subpath.
fn interior(outline: &BezPath, evenodd: bool) -> Reading<BezPath> {
    let mut closed = BezPath::new();
    let mut subpath: Vec<PathEl> = Vec::new();
    let mut finish = |subpath: &mut Vec<PathEl>| {
        if subpath.len() > 1 {
            closed.extend(subpath.drain(..));
            closed.close_path();
        }
        subpath.clear();
    };
    for element in outline.elements() {
        match element {
            PathEl::MoveTo(_) => {
                finish(&mut subpath);
                subpath.push(*element);
            }
            PathEl::ClosePath => finish(&mut subpath),
            _ => subpath.push(*element),
        }
    }
    finish(&mut subpath);
    if closed.is_empty() {
        return Ok(closed);
    }
    let bounds = closed.bounding_box();
    let extent = [bounds.x0, bounds.x1, bounds.y0, bounds.y1]
        .into_iter()
        .map(f64::abs)
        .fold(0.0, f64::max);
    if !extent.is_finite() {
        return Err("brush artwork exceeds the finite coordinate range".into());
    }
    let tolerance = (extent * (64.0 * f64::EPSILON)).max(1e-6);
    let topology = Topology::from_path(&closed, tolerance)
        .map_err(|_| "could not resolve brush artwork".to_owned())?;
    let filled = topology.contours(|winding| {
        if evenodd {
            winding % 2 != 0
        } else {
            winding != 0
        }
    });
    Ok(filled
        .contours()
        .flat_map(|contour| contour.path.iter())
        .collect())
}

enum Kind {
    Stretch { profile: Profile, ends: [f64; 2] },
    Scatter(Scatter),
}

struct Scatter {
    pattern: Pattern,
    orient: bool,
    overlap: Overlap,
}

/// One contour a stroke keeps after trim, as an open run from its start to
/// its end.
struct Piece {
    run: BezPath,
    /// A whole lap of a closed contour, whose two ends are one point.
    lap: bool,
}

/// The pieces of a contour that a stroke keeps. A closed contour kept whole
/// is one lap that begins where the trim starts and is left open there.
fn pieces(ctx: &Context, stroke: Node, contour: &Contour, cut: Option<Node>) -> Result<Vec<Piece>> {
    let data = match cut {
        Some(node) => super::trim_path(ctx, contour, node)?,
        None => contour.path.clone(),
    };
    let mut curve = path::curve(&data).map_err(|error| ctx.error(stroke, &error))?;
    let mut rotated = false;
    let compound = contour
        .trim_curve
        .as_ref()
        .is_some_and(trim::has_multiple_subpaths);
    if let Some(node) = cut
        && contour.closed
        && !compound
        && !curve.is_empty()
    {
        let start = ctx.trim_endpoint(node, "start", true)?;
        let end = ctx.trim_endpoint(node, "end", true)?;
        let span = end - start;
        if span > 64.0 {
            return Err(ctx.error(node, "a brushed piece allows at most 64 laps"));
        }
        let seam = start.rem_euclid(1.0);
        // As in Nothing's brushed trim, rounding just past one lap must
        // not turn the seam into an interior corner and add a sector.
        let laps = if span > 1. + 1e-9 { span } else { 1. };
        if trim::covers_full_turn(start, end) && (laps > 1.0 || seam > 0.0) {
            curve = trim::laps(&curve, seam, laps).map_err(|message| ctx.error(node, message))?;
            rotated = true;
        }
    }
    let mut pieces = Vec::new();
    let mut run = BezPath::new();
    let (mut first, mut last) = (Point::ORIGIN, Point::ORIGIN);
    let mut finish = |run: &mut BezPath, lap: bool| {
        let run = std::mem::take(run);
        if run.elements().len() > 1 {
            pieces.push(Piece { run, lap });
        }
    };
    for element in curve.elements() {
        match *element {
            PathEl::MoveTo(point) => {
                finish(&mut run, rotated);
                run.move_to(point);
                (first, last) = (point, point);
            }
            PathEl::ClosePath => {
                if last != first {
                    run.line_to(first);
                }
                finish(&mut run, true);
            }
            PathEl::LineTo(point) | PathEl::QuadTo(_, point) | PathEl::CurveTo(_, _, point) => {
                run.push(*element);
                last = point;
            }
        }
    }
    finish(&mut run, rotated);
    Ok(pieces)
}

/// Measure the selected interval on the full contour. Only scatter can
/// wrap its window around the seam or visit a slot on multiple laps.
fn original_window(
    ctx: &Context,
    contour: &Contour,
    cut: Option<Node>,
    progressive: bool,
) -> Result<[f64; 2]> {
    let Some(node) = cut else {
        return Ok([0., 1.]);
    };
    let wraps = contour.closed
        && !contour
            .trim_curve
            .as_ref()
            .is_some_and(trim::has_multiple_subpaths);
    let start = ctx.trim_endpoint(node, "start", wraps)?;
    let end = ctx.trim_endpoint(node, "end", wraps)?;
    if end <= start {
        return Ok([0., 0.]);
    }
    if progressive {
        if start < 0. || end > 1. {
            return Err(ctx.error(node, "progressive trim must stay within one authored lap"));
        }
        return Ok([start, end]);
    }
    if wraps {
        let span = end - start;
        // Scatter selects each center at most once, regardless of lap count.
        if trim::covers_full_turn(start, end) {
            return Ok([0., 1.]);
        }
        let from = start.rem_euclid(1.);
        return Ok([from, from + span]);
    }
    Ok([start, end])
}

/// A compound trim measures the total drawn length. Only its visibility
/// runs across a pen lift. Each contour keeps its own placement origin.
fn windows(
    pieces: &[Piece],
    window: [f64; 2],
    scatter_spacing: Option<f64>,
) -> Reading<Vec<[f64; 2]>> {
    if pieces.len() <= 1 || window == [0., 1.] {
        return Ok(vec![window; pieces.len()]);
    }
    let mut total = 0.;
    let mut bounds = Vec::with_capacity(pieces.len());
    for piece in pieces {
        let length = piece.run.perimeter(1e-9);
        let next = total + length;
        if !next.is_finite() || (length > 0. && next == total) {
            return Err("contour stretches exceed preview precision".into());
        }
        bounds.push([total, next]);
        total = next;
    }
    for bound in &mut bounds {
        let [from, to] = *bound;
        *bound = if from == to {
            [0., 0.]
        } else if let Some(spacing) = scatter_spacing {
            // Use the same pen-lift tolerance as native placement. Map
            // back to a fraction for the independently traced piece.
            scatter::interval(window, [from, to], total, spacing)
                .map_or([0., 0.], |range| range.map(|s| s / (to - from)))
        } else if window[1] <= from / total || window[0] >= to / total {
            [0., 0.]
        } else {
            window.map(|fraction| ((fraction * total - from) / (to - from)).clamp(0., 1.))
        };
    }
    Ok(bounds)
}

/// Both kinds use one stroke paint stack, for outline and tonal artwork alike.
pub(super) fn draw(
    ctx: &mut Context,
    stroke: Node,
    brush: Node,
    contour: &Contour,
    cut: Option<Node>,
    width: f64,
    attrs: &str,
) -> Result<String> {
    let brush_type = value(ctx, brush, "type", "")?;
    let scatter = match brush_type.as_str() {
        "stretch" | "stretch-progressive" => None,
        "scatter" => {
            if !brush.has_unqualified_attribute("spacing") {
                return Err(ctx.error(brush, "a scatter brush needs spacing"));
            }
            let spacing = ctx.required(brush, "spacing")?;
            let phase = ctx.scalar(brush, "phase", 0.)?;
            let orient = match value(ctx, brush, "orient", "none")?.as_str() {
                "auto" => true,
                "none" => false,
                _ => return Err(ctx.error(brush, "unknown brush orient")),
            };
            let raw = ctx
                .sample
                .optional_string(brush, "overlap")
                .map_err(|e| ctx.error(brush, &e))?;
            let overlap = Overlap::parse(raw.as_deref())
                .ok_or_else(|| ctx.error(brush, "unknown brush overlap"))?;
            let seed = ctx
                .sample
                .optional_string(brush, "seed")
                .map_err(|e| ctx.error(brush, &e))?;
            let variation = Variation::new(
                seed.as_deref(),
                ctx.scalar(brush, "size-variation", 0.)?,
                ctx.scalar(brush, "angle-variation", 0.)?,
            )
            .map_err(|e| ctx.error(brush, e))?;
            Some(Scatter {
                pattern: Pattern {
                    spacing,
                    phase,
                    variation,
                },
                orient,
                overlap,
            })
        }
        _ => return Err(ctx.error(brush, "unknown brush type")),
    };
    let profile = Profile::sample(ctx, stroke)?;
    if scatter.is_some() && !profile.is_empty() {
        return Err(ctx.error(stroke, "a width profile needs a stretch brush"));
    }
    let progressive = brush_type == "stretch-progressive";
    let (pieces, window) = if scatter.is_some() || progressive {
        (
            pieces(ctx, stroke, contour, None)?,
            original_window(ctx, contour, cut, progressive)?,
        )
    } else {
        (pieces(ctx, stroke, contour, cut)?, [0., 1.])
    };
    let kind = |length| match scatter {
        Some(settings) => Ok(Kind::Scatter(settings)),
        None => slice(ctx, brush, length).map(|ends| Kind::Stretch { profile, ends }),
    };
    let bytes = ctx.read_artwork(brush)?;
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        let image = tone::Image::decode(&bytes)
            .map_err(|error| ctx.error(brush, &format!("cannot decode brush artwork: {error}")))?;
        return image
            .draw(&kind(image.size()[0])?, &pieces, width, window, ctx, attrs)
            .map_err(|error| ctx.error(brush, &error));
    }
    let source = std::str::from_utf8(&bytes)
        .map_err(|_| ctx.error(brush, "brush artwork must be SVG or PNG"))?;
    let art = Art::parse(source).map_err(|error| ctx.error(brush, &error))?;
    let polygons = mark(&art, &kind(art.width)?, &pieces, width, window)
        .map_err(|error| ctx.error(brush, &error))?;
    if polygons.is_empty() {
        return Ok(String::new());
    }
    let mut data = String::new();
    for polygon in &polygons {
        for (index, point) in polygon.iter().enumerate() {
            let command = if index == 0 { 'M' } else { 'L' };
            write!(data, "{command}{} {}", rounded(point.x), rounded(point.y)).unwrap();
        }
        data.push('Z');
    }
    Ok(format!(r#"<path d="{data}" fill-rule="nonzero" {attrs}/>"#))
}

/// Four decimals keep a long outline readable and well inside its tolerance.
fn rounded(value: f64) -> f64 {
    let value = (value * 1e4).round() / 1e4;
    if value == 0.0 { 0.0 } else { value }
}

/// Closed polygons whose nonzero union is the mark.
fn mark(
    art: &Art,
    kind: &Kind,
    pieces: &[Piece],
    width: f64,
    window: [f64; 2],
) -> Reading<Vec<Polygon>> {
    let mut out = Vec::new();
    if width <= 0.0 || art.contours.is_empty() {
        return Ok(out);
    }
    let mut budget = Budget::default();
    match kind {
        Kind::Stretch { profile, ends } => {
            Fit::each(
                pieces,
                window,
                [art.width, art.height],
                width,
                profile,
                *ends,
                |trace, fit| stretch(&mut out, art, trace, fit, &mut budget),
            )?;
        }
        Kind::Scatter(settings) => {
            // Cache one outline accurate for the largest possible copy.
            // A trim that hides a large mark must not change the others.
            let scale = width / art.height * settings.pattern.variation.max_scale();
            let mut cached = None;
            settings.place(pieces, window, [art.width, art.height], width, |row| {
                // Reserve the work for the entire row before expanding it.
                let count = row.len() as f64;
                let (polygons, points) = match &cached {
                    Some(entry) => entry,
                    None => {
                        budget.afford(count * art.estimate(scale).1)?;
                        let polygons = art.polygons(CHORD / scale, None);
                        let points: f64 = polygons.iter().map(|p| p.len() as f64).sum();
                        cached.insert((polygons, points))
                    }
                };
                budget.spend(count * *points, 0.)?;
                for placed in row {
                    out.extend(
                        polygons
                            .iter()
                            .map(|polygon| polygon.iter().map(|point| placed * *point).collect()),
                    );
                }
                Ok(())
            })?;
        }
    }
    if out.iter().flatten().any(|point| !point.is_finite()) {
        return Err("brushed stroke exceeds preview precision".into());
    }
    Ok(out)
}

impl Piece {
    fn trace(&self) -> Reading<Option<Trace>> {
        if self.run.is_finite() {
            // A short source path may become thousands of cubic legs
            // after a multi-lap trim. Check the whole lookup table before
            // allocating any of it. Skip the extra pass on small paths.
            if self.run.elements().len() > POINTS as usize / (Leg::MAX_CELLS + 1) {
                let mut count = 0;
                for curve in self.run.segments() {
                    count += match curve {
                        PathSeg::Line(_) => 1,
                        _ => 1 + Leg::cells(curve.arclen(1e-3)),
                    };
                    if count > POINTS as usize {
                        return Err(TOO_MANY.into());
                    }
                }
            }
            let trace = Trace::new(&self.run);
            if trace.as_ref().is_none_or(|t| t.length.is_finite()) {
                return Ok(trace);
            }
        }
        Err("brushed contour exceeds preview precision".into())
    }
}

impl Scatter {
    /// One rigid transform per copy. PNG tips and SVG outlines use identical
    /// centers and face the original outgoing tangent, even at a cut.
    fn place(
        &self,
        pieces: &[Piece],
        window: [f64; 2],
        [w, h]: [f64; 2],
        width: f64,
        mut emit: impl FnMut(&mut dyn ExactSizeIterator<Item = Affine>) -> Reading<()>,
    ) -> Reading<()> {
        let size = Affine::scale(width / h) * Affine::translate((-w / 2., -h / 2.));
        let mut subpath = 0;
        let selected = windows(pieces, window, Some(self.pattern.spacing))?;
        for (piece, bounds) in pieces.iter().zip(selected) {
            // A pen lift starts another sequence. Empty runs have no
            // sequence. Count hidden runs without tracing all their curves.
            if bounds[0] >= bounds[1] {
                if piece.run.segments().any(|s| s.arclen(1e-9) > 0.) {
                    subpath += 1;
                }
                continue;
            }
            let Some(trace) = piece.trace()? else {
                continue;
            };
            let copies = scatter::placements(
                trace.length,
                bounds.map(|fraction| fraction * trace.length),
                piece.lap,
                self.pattern,
                subpath,
                COPIES,
            )?;
            subpath += 1;
            if copies.is_empty() {
                continue;
            }
            let mut row = copies.into_iter().map(|copy| {
                let (at, leaving) = trace.scatter_at(copy.distance);
                let mut placed = Affine::translate(at.to_vec2());
                if self.orient {
                    placed *= Affine::rotate(leaving.y.atan2(leaving.x));
                }
                if copy.rotation != 0. {
                    placed *= Affine::rotate(copy.rotation.to_radians());
                }
                if copy.scale != 1. {
                    placed *= Affine::scale(copy.scale);
                }
                placed * size
            });
            emit(&mut row)?;
        }
        Ok(())
    }
}

/// One open run measured by distance from its start.
struct Trace {
    legs: Vec<Leg>,
    length: f64,
}

struct Leg {
    curve: PathSeg,
    offset: f64,
    length: f64,
    /// Distance from the leg's start at evenly spaced curve parameters.
    /// A line needs none.
    marks: Vec<f64>,
}

impl Leg {
    const MAX_CELLS: usize = 4096;

    fn cells(rough: f64) -> usize {
        ((rough / STEP * 4.0).ceil() as usize).clamp(8, Self::MAX_CELLS)
    }

    fn new(curve: PathSeg, offset: f64) -> Self {
        if let PathSeg::Line(line) = curve {
            return Self {
                curve,
                offset,
                length: (line.p1 - line.p0).hypot(),
                marks: Vec::new(),
            };
        }
        let rough = curve.arclen(1e-3);
        let cells = Self::cells(rough);
        let accuracy = (rough * 1e-9).max(f64::MIN_POSITIVE);
        let mut marks = Vec::with_capacity(cells + 1);
        let mut length = 0.0;
        marks.push(length);
        for cell in 0..cells {
            let from = cell as f64 / cells as f64;
            let to = (cell + 1) as f64 / cells as f64;
            length += curve.subsegment(from..to).arclen(accuracy);
            marks.push(length);
        }
        Self {
            curve,
            offset,
            length,
            marks,
        }
    }

    fn parameter(&self, distance: f64) -> f64 {
        if distance <= 0.0 {
            return 0.0;
        }
        if distance >= self.length {
            return 1.0;
        }
        if self.marks.is_empty() {
            return distance / self.length;
        }
        let cells = self.marks.len() - 1;
        let cell = self
            .marks
            .partition_point(|mark| *mark <= distance)
            .clamp(1, cells)
            - 1;
        let (from, to) = (self.marks[cell], self.marks[cell + 1]);
        let within = if to > from {
            (distance - from) / (to - from)
        } else {
            0.0
        };
        (cell as f64 + within) / cells as f64
    }
}

fn unit(vector: Vec2) -> Vec2 {
    let length = vector.hypot();
    if length > 0.0 && length.is_finite() {
        vector / length
    } else {
        Vec2::new(1.0, 0.0)
    }
}

impl Trace {
    fn new(run: &BezPath) -> Option<Self> {
        let mut legs = Vec::new();
        let mut offset = 0.0;
        for curve in run.segments() {
            let leg = Leg::new(curve, offset);
            if leg.length > 0.0 {
                offset += leg.length;
                legs.push(leg);
            }
        }
        // A length too large for f64 is kept, so that it is reported.
        (offset > 0.0).then_some(Self {
            legs,
            length: offset,
        })
    }

    /// The product of a decimal spacing and an index may land just short
    /// of a corner, especially after subtracting translated coordinates.
    /// Use its outgoing heading within roundoff, keeping the center fixed.
    fn scatter_at(&self, distance: f64) -> (Point, Vec2) {
        let after = self.legs.partition_point(|leg| leg.offset <= distance);
        let index = after.saturating_sub(1);
        let (at, heading) = self.on_leg(index, distance);
        if let Some(next) = self.legs.get(after) {
            let error = 2. * f64::EPSILON * distance.max(at.x.abs()).max(at.y.abs());
            let guard = 1e-5 * self.legs[index].length.min(next.length);
            if next.offset - distance <= error.min(guard) {
                return (at, unit(path::heading(next.curve, 0.)));
            }
        }
        (at, heading)
    }

    /// The point at a distance and the unit direction of travel there. Where
    /// two legs meet, `leaving` chooses the one that follows.
    fn at(&self, distance: f64, leaving: bool) -> (Point, Vec2) {
        let distance = distance.clamp(0.0, self.length);
        let index = self
            .legs
            .partition_point(|leg| {
                let end = leg.offset + leg.length;
                if leaving {
                    end <= distance
                } else {
                    end < distance
                }
            })
            .min(self.legs.len() - 1);
        self.on_leg(index, distance)
    }

    fn on_leg(&self, index: usize, distance: f64) -> (Point, Vec2) {
        let leg = &self.legs[index];
        let t = leg.parameter(distance - leg.offset);
        (leg.curve.eval(t), unit(path::heading(leg.curve, t)))
    }
}

/// A place where the contour's direction jumps.
struct Corner {
    at: f64,
    vertex: Point,
    before: Vec2,
    after: Vec2,
    turn: f64,
    sweep: bool,
}

fn corners(trace: &Trace, fit: &Fit<'_>) -> Vec<Corner> {
    let mut corners = Vec::new();
    for pair in trace.legs.windows(2) {
        let before = unit(path::heading(pair[0].curve, 1.0));
        let after = unit(path::heading(pair[1].curve, 0.0));
        let (cross, dot) = (before.cross(after), before.dot(after));
        // A contour that doubles back has no side to turn toward. Read it
        // as a clockwise half turn.
        let turn = if dot < 0.0 && cross.abs() <= 1e-9 {
            PI
        } else {
            cross.atan2(dot)
        };
        if turn.abs() > CORNER {
            let vertex = pair[1].curve.start();
            corners.push(Corner {
                at: pair[1].offset,
                vertex,
                before,
                after,
                turn,
                sweep: fit.reveal.is_none_or(|window| {
                    let vertex = [vertex.x, vertex.y];
                    window.shows(pair[1].offset, vertex, f64::EPSILON) == [true; 2]
                }),
            });
        }
    }
    corners
}

/// Part of a smooth run of the contour, in distance from the piece's start.
struct Section {
    from: f64,
    to: f64,
    /// A bend tight enough to need short slabs.
    tight: bool,
    /// Signed offsets, at `from` and at `to`, where the normals at the two
    /// ends meet. Past that point the fit turns the artwork over.
    fold: Option<[f64; 2]>,
}

/// Where the normals of two nearby frames meet, as a signed offset along
/// each. Normals of a circular arc meet at its center whatever the distance
/// between them, so the split does not lean on an estimate of curvature.
fn meeting((p0, t0): (Point, Vec2), (p1, t1): (Point, Vec2)) -> Option<[f64; 2]> {
    let (n0, n1) = (Vec2::new(-t0.y, t0.x), Vec2::new(-t1.y, t1.x));
    let (sine, between) = (n0.cross(n1), p1 - p0);
    let offsets = [between.cross(n1) / sine, between.cross(n0) / sine];
    // A short slab of a tight bend turns one way from end to end.
    (offsets[0].is_finite() && offsets[1].is_finite() && offsets[0] * offsets[1] > 0.0)
        .then_some(offsets)
}

/// Divide a smooth run so that every fitted edge stays within `CHORD` of
/// the true image, and so that folded artwork can be told from the rest.
fn sections(
    trace: &Trace,
    from: f64,
    to: f64,
    width: f64,
    budget: &mut Budget,
) -> Reading<Vec<Section>> {
    let span = to - from;
    let count = (span / STEP).ceil().max(1.0) as usize;
    let inset = span * 1e-3 / count as f64;
    let frame = |at: f64| trace.at(at.clamp(from + inset, to - inset), true);
    let mut out: Vec<Section> = Vec::new();
    for index in 0..count {
        let a = from + span * index as f64 / count as f64;
        let b = if index + 1 == count {
            to
        } else {
            from + span * (index + 1) as f64 / count as f64
        };
        let (p, q) = (frame(a).1, frame(b).1);
        let turn = p.cross(q).atan2(p.dot(q));
        let curvature = turn / (b - a);
        let outer = 1.0 / curvature.abs().max(f64::MIN_POSITIVE) + width / 2.0;
        let folds = curvature.abs() * width / 2.0 >= TIGHT;
        if !folds && turn * turn * outer / 8.0 <= CHORD {
            match out.last_mut() {
                Some(last) if !last.tight => last.to = b,
                _ => out.push(Section {
                    from: a,
                    to: b,
                    tight: false,
                    fold: None,
                }),
            }
            continue;
        }
        let parts = (turn.abs() / (8.0 * CHORD / outer).sqrt()).ceil().max(1.0) as usize;
        // One section per step has already been charged.
        budget.spend(parts as f64 - 1., 0.)?;
        for part in 0..parts {
            let start = a + (b - a) * part as f64 / parts as f64;
            let end = if part + 1 == parts {
                b
            } else {
                a + (b - a) * (part + 1) as f64 / parts as f64
            };
            out.push(Section {
                from: start,
                to: end,
                tight: true,
                fold: meeting(frame(start), frame(end)),
            });
        }
    }
    Ok(out)
}

/// The line in the artwork beyond which a run's bends turn the artwork
/// over, on one side of the center line. Its image is the path of the points
/// where neighboring normals meet.
struct Fold {
    /// Artwork x where the line changes direction, in rising order.
    edges: Vec<f64>,
    /// Artwork y of the line at each edge. Where the run does not fold on
    /// this side the line runs outside the artwork box.
    lines: Vec<f64>,
    /// Which side of the center line it lies on.
    sign: f64,
}

impl Fold {
    fn new(sections: &[Section], fit: &Fit<'_>, sign: f64) -> Option<Self> {
        let own = |section: &Section| {
            section
                .fold
                .filter(|[first, _]| (*first > 0.0) == (sign > 0.0))
        };
        if !sections.iter().any(|section| own(section).is_some()) {
            return None;
        }
        let height = fit.size[1];
        let middle = height / 2.0;
        let away = middle + sign * height;
        let line = |offset: f64, distance: f64| {
            let width = fit.width(distance);
            if width > 0.0 {
                (middle + offset * height / width).clamp(-height, 2.0 * height)
            } else {
                away
            }
        };
        let (mut edges, mut lines) = (Vec::new(), Vec::new());
        for index in 0..=sections.len() {
            let before = index.checked_sub(1).map(|index| &sections[index]);
            let after = sections.get(index);
            let distance = after.map_or_else(|| sections[index - 1].to, |section| section.from);
            let at = fit.x(distance);
            let folds = (before.and_then(own), after.and_then(own));
            // Where a bend begins or ends at once, so does its fold. The
            // line leaves the artwork across a sliver of the unfolded slab.
            if let ((None, Some(_)), Some(slab)) = (folds, before) {
                edges.push(at - (fit.x(slab.to) - fit.x(slab.from)) * RAMP);
                lines.push(away);
            }
            edges.push(at);
            lines.push(match folds {
                (Some([_, before]), Some([after, _])) => line((before + after) / 2.0, distance),
                (Some([_, only]), None) | (None, Some([only, _])) => line(only, distance),
                (None, None) => away,
            });
            if let ((Some(_), None), Some(slab)) = (folds, after) {
                edges.push(at + (fit.x(slab.to) - fit.x(slab.from)) * RAMP);
                lines.push(away);
            }
        }
        for i in 1..edges.len() {
            if edges[i] <= edges[i - 1] {
                edges[i] = edges[i - 1].next_up();
            }
        }
        Some(Self { edges, lines, sign })
    }

    fn at(&self, x: f64) -> f64 {
        let last = self.edges.len() - 1;
        let slab = self.edges.partition_point(|edge| *edge <= x).clamp(1, last) - 1;
        let width = self.edges[slab + 1] - self.edges[slab];
        let within = if width > 0.0 {
            ((x - self.edges[slab]) / width).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.lines[slab] + (self.lines[slab + 1] - self.lines[slab]) * within
    }

    /// The part of a closed polygon on the near side of the line, where the
    /// contour runs, or on the far side.
    fn part(&self, polygon: &[Point], near: bool, budget: &mut Budget) -> Reading<Polygon> {
        let polygon = split(polygon, &self.edges[1..self.edges.len() - 1], budget)?;
        let facing = if near { self.sign } else { -self.sign };
        // The line is straight between its edges and so is every edge of
        // the polygon, so the side changes evenly along each one.
        let sides: Vec<f64> = polygon
            .iter()
            .map(|point| (self.at(point.x) - point.y) * facing)
            .collect();
        if sides.iter().all(|side| *side >= 0.0) {
            return Ok(polygon);
        }
        let mut kept: Vec<(Point, bool)> = Vec::new();
        for (index, a) in polygon.iter().enumerate() {
            let next = (index + 1) % polygon.len();
            let (b, from, to) = (polygon[next], sides[index], sides[next]);
            if (from >= 0.0) != (to >= 0.0) {
                budget.spend(1., 0.)?;
                kept.push((a.lerp(b, from / (from - to)), true));
            }
            if to >= 0.0 {
                kept.push((b, false));
            }
        }
        // Between the place where the outline leaves this side and the
        // place where it returns, the part follows the line.
        let mut out = Vec::with_capacity(kept.len());
        for (index, (point, leaves)) in kept.iter().enumerate() {
            out.push(*point);
            let (next, returns) = kept[(index + 1) % kept.len()];
            if *leaves && returns {
                let (low, high) = (point.x.min(next.x), point.x.max(next.x));
                let passed = self.edges.partition_point(|edge| *edge <= low)
                    ..self.edges.partition_point(|edge| *edge < high);
                budget.spend(passed.len() as f64, 0.)?;
                let line = passed.map(|edge| Point::new(self.edges[edge], self.lines[edge]));
                if point.x <= next.x {
                    out.extend(line);
                } else {
                    out.extend(line.rev());
                }
            }
        }
        Ok(out)
    }
}

/// Where a collapsed middle meets a corner, an entire interval of artwork
/// x turns about the vertex. The ordinary end columns cover ink touching
/// either slice. Any additional ink at a given y must have an edge inside
/// the interval. Project those edges one by one so gaps between streaks
/// stay clear even if their outlines join elsewhere.
fn projected_edges(polygons: &[Polygon], low: f64, high: f64) -> Vec<[f64; 2]> {
    let mut spans = Vec::new();
    for polygon in polygons {
        for (i, &a) in polygon.iter().enumerate() {
            let b = polygon[(i + 1) % polygon.len()];
            let (a, b) = if a.x < b.x { (a, b) } else { (b, a) };
            if b.x < low || a.x > high || a.y == b.y {
                continue;
            }
            let y = |x: f64| a.y + (b.y - a.y) * ((x - a.x) / (b.x - a.x));
            let first = if a.x < low { y(low) } else { a.y };
            let last = if b.x > high { y(high) } else { b.y };
            spans.push([first.min(last), first.max(last)]);
        }
    }
    spans.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]));
    spans.dedup_by(|next, previous| {
        if next[0] <= previous[1] {
            previous[1] = previous[1].max(next[1]);
            true
        } else {
            false
        }
    });
    spans
}

/// Intersect in the artwork box. A mask on the finished picture could
/// admit ink from a later pass at a crossing. A diagonal made by clipping
/// against the advancing bristles needs its own samples to follow a bend.
fn revealed_polygons(
    polygons: Vec<Polygon>,
    reveal: crate::progressive::Window,
    stride: f64,
    budget: &Budget,
) -> Reading<Vec<Polygon>> {
    let rings: Vec<Vec<_>> = polygons
        .into_iter()
        .map(|ring| ring.into_iter().map(|p| [p.x, p.y]).collect())
        .collect();
    let mut count = 0.;
    let mut result = Vec::new();
    for ring in reveal.clip(&rings)? {
        let mut polygon = Vec::with_capacity(ring.len());
        for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            let (from, to) = (Point::new(a[0], a[1]), Point::new(b[0], b[1]));
            let steps = (to - from).hypot() / stride;
            let steps = if steps > 1.01 { steps.ceil() } else { 1. };
            count += steps;
            budget.afford(count)?;
            polygon.push(from);
            polygon.extend((1..steps as usize).map(|i| from.lerp(to, i as f64 / steps)));
        }
        if polygon.len() >= 3 {
            result.push(polygon);
        }
    }
    Ok(result)
}

/// Fit one copy of the artwork to the run.
///
/// Artwork x maps to distance with any protected ends. Artwork y maps to
/// a signed offset along the normal, scaled to the width at that distance.
/// The normal is the direction
/// of travel turned a quarter turn from +x toward +y, so a straight run
/// along +x reproduces the artwork. Coverage is the image of the ink: where
/// a tight bend folds the artwork over itself the folded part still counts.
/// A corner is the limit of a round bend, so the artwork column at the
/// corner turns about the vertex.
///
/// The parts of the mark overlap and never merely share an edge. Fillers
/// lose coverage along an edge that two parts share, and more where many
/// parts meet at one point.
fn stretch(
    out: &mut Vec<Polygon>,
    art: &Art,
    trace: &Trace,
    fit: &Fit<'_>,
    budget: &mut Budget,
) -> Reading<()> {
    let scale = fit.scale();
    let corners = corners(trace, fit);
    // Each run between corners clips every outline point, and each run
    // keeps a section for each STEP of its length.
    let runs = corners.len() as f64 + 1.0;
    let steps = trace.length / STEP + runs;
    budget.afford(art.estimate(scale).0 + steps)?;
    let mut polygons = art.polygons(CHORD / scale, Some(STEP / scale));
    if let Some(reveal) = fit.reveal {
        polygons = revealed_polygons(polygons, reveal, STEP / scale, budget)?;
        if polygons.is_empty() {
            return Ok(());
        }
    }
    let points: f64 = polygons.iter().map(|polygon| polygon.len() as f64).sum();
    budget.spend(points + steps, points * runs)?;
    let place =
        |at: Point, tangent: Vec2, offset: f64| at + Vec2::new(-tangent.y, tangent.x) * offset;
    let knots = fit.knots();
    budget.spend(knots.len() as f64, 0.)?;
    // Locate the relevant stops for each run without visiting every stop
    // at every corner. Two touching slices have distinct artwork x values.
    let mut edges: Vec<_> = knots
        .iter()
        .flat_map(|&s| fit.columns(s).map(|(x, _)| x))
        .collect();
    edges.sort_by(f64::total_cmp);
    edges.dedup();
    let jumps: Vec<_> = knots
        .iter()
        .filter_map(|&s| {
            let [(x, before), (_, after)] = fit.columns(s);
            (before != after).then_some((x, before, after))
        })
        .collect();
    // The path of a column point as the column turns about a corner, from
    // one share of the turn to another.
    let sweep = |corner: &Corner,
                 offset: f64,
                 from: f64,
                 to: f64,
                 budget: &mut Budget|
     -> Reading<Polygon> {
        if offset == 0.0 {
            return Ok(vec![corner.vertex]);
        }
        let steps =
            ((corner.turn.abs() / (8.0 * CHORD / offset.abs()).sqrt()).ceil() as usize).max(1);
        budget.spend(steps as f64 + 1., 0.)?;
        let normal = Vec2::new(-corner.before.y, corner.before.x);
        Ok((0..=steps)
            .map(|step| {
                let share = from + (to - from) * step as f64 / steps as f64;
                let (sin, cos) = (corner.turn * share).sin_cos();
                corner.vertex
                    + Vec2::new(
                        normal.x * cos - normal.y * sin,
                        normal.x * sin + normal.y * cos,
                    ) * offset
            })
            .collect())
    };

    // If the two slices touch at a turn, the middle has no length but
    // still sweeps sectors. The two sides of the route turn separately.
    for corner in &corners {
        let [(low, _), (high, width)] = fit.columns(corner.at);
        if corner.sweep && low < high && width > 0. {
            budget.spend(0., points)?;
            for span in projected_edges(&polygons, low, high) {
                let [a, b] = span.map(|y| fit.offset(corner.at, y));
                for (from, to) in [(a, b.min(0.)), (a.max(0.), b)] {
                    if from >= to {
                        continue;
                    }
                    let mut sector = sweep(corner, from, 0., 1., budget)?;
                    sector.extend(sweep(corner, to, 1., 0., budget)?);
                    if area(&sector) < 0. {
                        sector.reverse();
                    }
                    out.push(sector);
                }
            }
        }
    }

    // Between corners the fit is smooth. Cut the artwork into one slab per
    // smooth run so that no outline edge bridges a corner.
    let mut cuts = vec![0.0];
    cuts.extend(corners.iter().map(|corner| corner.at));
    cuts.push(trace.length);
    for (run, ends) in cuts.windows(2).enumerate() {
        let entering = run.checked_sub(1).map(|index| &corners[index]);
        let leaving = corners.get(run);
        let low = fit.columns(ends[0])[1].0;
        let high = fit.columns(ends[1])[0].0;
        let lay = |out: &mut Vec<Polygon>,
                   points: &[Point],
                   reverse: bool,
                   budget: &mut Budget|
         -> Reading<()> {
            if points.len() < 3 {
                return Ok(());
            }
            let mut mapped: Polygon = Vec::with_capacity(points.len());
            for (index, point) in points.iter().enumerate() {
                // The corner whose column this vertex lies on, and the
                // shares of its turn at this run's side and at the other.
                // A cut just shy of the column in artwork coordinates can
                // land exactly on it in path distance. Keep this run's tangent.
                let distance = fit.distance(point.x).clamp(0.0, trace.length);
                let (corner, home, away) = match (entering, leaving) {
                    (Some(corner), _)
                        if point.x <= low || (!corner.sweep && distance <= corner.at) =>
                    {
                        (corner, 1.0, 0.0)
                    }
                    (_, Some(corner))
                        if point.x >= high || (!corner.sweep && distance >= corner.at) =>
                    {
                        (corner, 0.0, 1.0)
                    }
                    _ => {
                        let (at, tangent) = trace.at(distance, true);
                        if let Ok(i) = jumps.binary_search_by(|j| j.0.total_cmp(&point.x)) {
                            budget.spend(1., 0.)?;
                            // An edge through a step reaches the old width
                            // and leaves at the new one at the same x.
                            let (_, before, after) = jumps[i];
                            let y = point.y / art.height - 0.5;
                            for neighbor in [
                                (index + points.len() - 1) % points.len(),
                                (index + 1) % points.len(),
                            ] {
                                let w = if points[neighbor].x < point.x {
                                    before
                                } else {
                                    after
                                };
                                mapped.push(place(at, tangent, y * w));
                            }
                        } else {
                            mapped.push(place(at, tangent, fit.offset(distance, point.y)));
                        }
                        continue;
                    }
                };
                let facing = if home == 0.0 {
                    corner.before
                } else {
                    corner.after
                };
                let [(_, before), (_, after)] = fit.columns(corner.at);
                if !corner.sweep {
                    let width = if home == 0. { before } else { after };
                    mapped.push(place(
                        corner.vertex,
                        facing,
                        (point.y / art.height - 0.5) * width,
                    ));
                    continue;
                }
                let step = home == 0. && before != after;
                let incoming =
                    || place(corner.vertex, facing, (point.y / art.height - 0.5) * before);
                let offset = |y| (y / art.height - 0.5) * after;
                // At a width step the arriving leg must reach the vertex
                // before the column changes width and sweeps the corner.
                if step && points[(index + points.len() - 1) % points.len()].x < high {
                    budget.spend(1., 0.)?;
                    mapped.push(incoming());
                }
                mapped.push(place(corner.vertex, facing, offset(point.y)));
                let next = points[(index + 1) % points.len()];
                if (home == 0.0 && next.x < high) || (home == 1.0 && next.x > low) {
                    if step {
                        budget.spend(1., 0.)?;
                        mapped.push(incoming());
                    }
                    continue;
                }
                // An edge along the column. The column turns about the
                // vertex, and each side of the center line sweeps a sector.
                let (first, last) = (offset(point.y), offset(next.y));
                let halves = if first * last < 0.0 {
                    vec![(first, 0.0), (0.0, last)]
                } else {
                    vec![(first, last)]
                };
                for (half, (from, to)) in halves.into_iter().enumerate() {
                    if half > 0 {
                        mapped.push(corner.vertex);
                    }
                    if from == to {
                        continue;
                    }
                    let mut sector = sweep(corner, from, home, away, budget)?;
                    sector.extend(sweep(corner, to, away, home, budget)?);
                    // The sweep runs forward on the outside of the turn and
                    // backward on the inside. A sector that runs the way
                    // its part does joins the part, so that the next run's
                    // part overlaps it. The others stand alone.
                    let outside = (from + to) * corner.turn < 0.0;
                    if outside != reverse {
                        mapped.extend_from_slice(&sector[1..sector.len() - 1]);
                    } else {
                        if !outside {
                            sector.reverse();
                        }
                        let sector = straighten(&sector);
                        if sector.len() >= 3 {
                            out.push(sector);
                        }
                    }
                }
            }
            if reverse {
                mapped.reverse();
            }
            let mapped = straighten(&mapped);
            if mapped.len() >= 3 {
                out.push(mapped);
            }
            Ok(())
        };

        let sections = sections(trace, ends[0], ends[1], fit.widest(), budget)?;
        let from = edges.partition_point(|&x| x <= low);
        let to = edges.partition_point(|&x| x < high);
        let mut seams: Vec<f64> = sections[1..]
            .iter()
            .map(|section| fit.x(section.from))
            .chain(edges[from..to.max(from)].iter().copied())
            .collect();
        seams.sort_by(f64::total_cmp);
        seams.dedup();
        let folds: Vec<Fold> = [1.0, -1.0]
            .into_iter()
            .filter_map(|sign| Fold::new(&sections, fit, sign))
            .collect();
        for polygon in &polygons {
            // A vertex at every seam keeps the fitted edges short where
            // the run bends.
            let inside = clip(polygon, low, true, budget)?;
            let slab = clip(&inside, high, false, budget)?;
            let whole = split(&slab, &seams, budget)?;
            if whole.len() < 3 {
                continue;
            }
            // Beyond a fold the fit turns the artwork over. Reverse that
            // part so it adds to what it lands on.
            let mut body = whole.clone();
            for fold in &folds {
                lay(out, &fold.part(&whole, false, budget)?, true, budget)?;
                body = fold.part(&body, true, budget)?;
            }
            lay(out, &body, false, budget)?;
        }
    }
    Ok(())
}

/// Twice-signed area is positive for a polygon that runs clockwise on a
/// y-down canvas.
fn area(polygon: &[Point]) -> f64 {
    let mut sum = 0.0;
    for (index, a) in polygon.iter().enumerate() {
        let b = polygon[(index + 1) % polygon.len()];
        sum += a.x * b.y - b.x * a.y;
    }
    sum
}

/// Keep the part of a closed polygon on one side of a line of constant x.
/// Every new vertex lies exactly on that line, so neighboring slabs meet.
fn clip(polygon: &[Point], edge: f64, keep_greater: bool, budget: &mut Budget) -> Reading<Polygon> {
    let inside = |point: &Point| {
        if keep_greater {
            point.x >= edge
        } else {
            point.x <= edge
        }
    };
    if polygon.iter().all(inside) {
        return Ok(polygon.to_vec());
    }
    let mut out = Vec::new();
    for (index, a) in polygon.iter().enumerate() {
        let b = &polygon[(index + 1) % polygon.len()];
        if inside(a) != inside(b) {
            budget.spend(1., 0.)?;
            let t = (edge - a.x) / (b.x - a.x);
            out.push(Point::new(edge, a.y + (b.y - a.y) * t));
        }
        if inside(b) {
            out.push(*b);
        }
    }
    Ok(out)
}

/// Drop the vertices of a closed polygon that stray less than half of `CHORD`
/// from the line between the vertices kept around them. A fit places many
/// vertices on a straight stretch, and an outline of many short edges fills
/// less evenly than one of few long ones.
fn straighten(polygon: &[Point]) -> Polygon {
    let count = polygon.len();
    if count < 4 {
        return polygon.to_vec();
    }
    let stray = |point: Point, from: Point, to: Point| {
        let along = to - from;
        let reach = along.hypot2();
        let share = if reach > 0.0 {
            ((point - from).dot(along) / reach).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (point - from.lerp(to, share)).hypot()
    };
    // Open the ring at its first vertex and at the one farthest from it.
    let far = (1..count)
        .max_by(|a, b| {
            (polygon[*a] - polygon[0])
                .hypot2()
                .total_cmp(&(polygon[*b] - polygon[0]).hypot2())
        })
        .unwrap_or(1);
    let mut kept = vec![false; count];
    (kept[0], kept[far]) = (true, true);
    let mut spans = vec![(0, far), (far, count)];
    while let Some((from, to)) = spans.pop() {
        let (first, last) = (polygon[from], polygon[to % count]);
        let worst = (from + 1..to)
            .map(|index| (stray(polygon[index], first, last), index))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((distance, index)) = worst
            && distance > CHORD / 2.0
        {
            kept[index] = true;
            spans.extend([(from, index), (index, to)]);
        }
    }
    polygon
        .iter()
        .zip(kept)
        .filter_map(|(point, kept)| kept.then_some(*point))
        .collect()
}

/// Give a closed polygon a vertex wherever an edge crosses one of the lines
/// of constant x, listed in rising order.
fn split(polygon: &[Point], lines: &[f64], budget: &mut Budget) -> Reading<Polygon> {
    let mut out = Vec::with_capacity(polygon.len());
    for (index, a) in polygon.iter().enumerate() {
        let b = polygon[(index + 1) % polygon.len()];
        out.push(*a);
        // An upright edge crosses no line. It may lie on one, and then the
        // two counts below would not bound a range.
        if a.x == b.x {
            continue;
        }
        let (low, high) = (a.x.min(b.x), a.x.max(b.x));
        let crossed = &lines[lines.partition_point(|line| *line <= low)
            ..lines.partition_point(|line| *line < high)];
        // Each width stop may cut many edges. Charge their intersections
        // before allocating the additional vertices.
        budget.spend(crossed.len() as f64, 0.)?;
        let cut = |line: &f64| Point::new(*line, a.y + (b.y - a.y) * (*line - a.x) / (b.x - a.x));
        if a.x < b.x {
            out.extend(crossed.iter().map(cut));
        } else {
            out.extend(crossed.iter().rev().map(cut));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn artwork(width: f64, height: f64, body: &str) -> Art {
        Art::parse(&format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}">{body}</svg>"#
        ))
        .unwrap()
    }

    fn uniform() -> Kind {
        Kind::Stretch {
            profile: Profile::default(),
            ends: [0.; 2],
        }
    }

    fn fitted(art: &Art, kind: Kind, run: &str, lap: bool, width: f64) -> Vec<Polygon> {
        let piece = Piece {
            run: path::curve(run).unwrap(),
            lap,
        };
        mark(art, &kind, &[piece], width, [0., 1.]).unwrap()
    }

    /// Whether the nonzero union of the polygons holds a point.
    fn covers(mark: &[Polygon], x: f64, y: f64) -> bool {
        let mut winding = 0;
        for polygon in mark {
            for (index, a) in polygon.iter().enumerate() {
                let b = polygon[(index + 1) % polygon.len()];
                if (a.y <= y) != (b.y <= y) {
                    let cross = a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y);
                    if cross > x {
                        winding += if b.y > a.y { 1 } else { -1 };
                    }
                }
            }
        }
        winding != 0
    }

    const BOX: &str = r#"<path d="M0 0H100V20H0Z"/>"#;

    #[test]
    fn progressive_reveal_keeps_dry_gaps_and_uses_the_protected_tip() {
        let art = artwork(
            100.,
            20.,
            r#"<path d="M0 0H40V20H0ZM50 0H90V10H100V20H50Z"/>"#,
        );
        let pieces = [Piece {
            run: path::curve("M0 0H100").unwrap(),
            lap: false,
        }];
        let kind = Kind::Stretch {
            profile: Profile::default(),
            ends: [0., 20.],
        };
        let pull = |bounds| mark(&art, &kind, &pieces, 20., bounds).unwrap();
        let early = pull([0., 0.05]);
        let half = pull([0., 0.6]);
        let later = pull([0.3, 0.8]);
        let full = pull([0., 1.]);
        // The upper bristles trail the tip by ten, even on a short pull.
        assert!(covers(&early, 3., 5.) && !covers(&early, 3., -5.));
        assert!(covers(&half, 55., 5.) && !covers(&half, 55., -5.));
        assert!(covers(&later, 55., -5.));
        assert!(covers(&full, 95., 5.) && !covers(&full, 95., -5.));
        assert!(covers(&half, 25., 5.) && !covers(&later, 25., 5.));
        for step in [&half, &later, &full] {
            assert!(covers(step, 35., 5.) && !covers(step, 45., 5.));
        }
    }

    #[test]
    fn progressive_decimal_cuts_end_on_the_selected_side_of_the_turn() {
        let art = artwork(100., 20., BOX);
        for (d, at) in [
            ("M-65.8 0H0V74.2", 0.47),
            ("M-67.2 0H0V72.8", 0.48),
            ("M-67.9 0H0V72.1", 0.485),
        ] {
            let pieces = [Piece {
                run: path::curve(d).unwrap(),
                lap: false,
            }];
            let draw = |range| mark(&art, &uniform(), &pieces, 48., range).unwrap();
            let before = draw([0., at]);
            let after = draw([at, 1.]);
            assert!(
                covers(&before, -1., -18.) && !covers(&before, 10., -10.),
                "{d}"
            );
            assert!(covers(&after, 18., 1.) && !covers(&after, 10., -10.), "{d}");
            assert!(covers(&draw([0., at + 0.001]), 10., -10.), "{d}");
            assert!(covers(&draw([at - 0.001, 1.]), 10., -10.), "{d}");
        }
    }

    #[test]
    fn progressive_trim_spans_pen_lifts_but_each_taper_has_its_own_fit() {
        let art = artwork(100., 20., r#"<path d="M0 0L100 10L0 20Z"/>"#);
        let pieces = ["M0 0H100", "M0 40H200"].map(|d| Piece {
            run: path::curve(d).unwrap(),
            lap: false,
        });
        // Select 50..200 along the full 300 units. The first fifty
        // units of the second run still map to a quarter of its taper.
        let trim = mark(&art, &uniform(), &pieces, 20., [1. / 6., 2. / 3.]).unwrap();
        assert!(!covers(&trim, 25., 0.) && covers(&trim, 60., 3.));
        assert!(covers(&trim, 80., 45.) && !covers(&trim, 110., 40.));
        let second = mark(&art, &uniform(), &pieces, 20., [1. / 3., 1.]).unwrap();
        assert!(!covers(&second, 60., 3.) && covers(&second, 110., 40.));
    }

    #[test]
    fn decimal_scatter_spacing_faces_the_outgoing_leg_at_a_corner() {
        for (d, vertex) in [
            ("M40 40H136.9V160", Point::new(136.9, 40.)),
            ("M340 250H436.9V370", Point::new(436.9, 250.)),
            ("M1000 250H1096.9V370", Point::new(1096.9, 250.)),
        ] {
            let trace = Trace::new(&path::curve(d).unwrap()).unwrap();
            let (at, tangent) = trace.scatter_at(3. * 32.3);
            assert!(at.distance(vertex) < 1e-12);
            assert!(tangent.y > 0.999999);
            assert!(trace.scatter_at(96.899).1.x > 0.999999);
            assert!(trace.scatter_at(trace.length).1.y > 0.999999);
        }
    }

    #[test]
    fn oversized_trace_is_rejected_before_building_the_lookup_table() {
        // 64 cubics per lap times 64 laps would allocate 4096 tables
        // of 4097 doubles (over 128 MiB) before checking the fit.
        let mut run = BezPath::new();
        run.move_to((0., 0.));
        for _ in 0..(64 * 32) {
            run.curve_to((200., 0.), (400., 0.), (600., 0.));
            run.curve_to((400., 0.), (200., 0.), (0., 0.));
        }
        let piece = Piece { run, lap: true };
        assert!(matches!(piece.trace(), Err(e) if e == TOO_MANY));
    }

    #[test]
    fn a_full_box_paints_the_plain_band_with_butt_ends() {
        let art = artwork(100., 20., BOX);
        let mark = fitted(&art, uniform(), "M10 30H210", false, 12.);
        assert!(covers(&mark, 110., 35.5) && covers(&mark, 110., 24.5));
        assert!(!covers(&mark, 110., 36.5) && !covers(&mark, 110., 23.5));
        assert!(covers(&mark, 10.5, 30.) && covers(&mark, 209.5, 30.));
        assert!(!covers(&mark, 9.5, 30.) && !covers(&mark, 210.5, 30.));
    }

    #[test]
    fn the_whole_artwork_is_fitted_to_the_piece() {
        // A taper from the full height at its start to a point at its end.
        let art = artwork(100., 20., r#"<path d="M0 0L100 10L0 20Z"/>"#);
        let half = fitted(&art, uniform(), "M0 0H100", false, 20.);
        let whole = fitted(&art, uniform(), "M0 0H200", false, 20.);
        // Half way along either piece the taper is half as tall.
        assert!(covers(&half, 50., 4.5) && !covers(&half, 50., 5.5));
        assert!(covers(&whole, 100., 4.5) && !covers(&whole, 100., 5.5));
        // The same point changes as the piece grows.
        assert!(!covers(&half, 50., 7.) && covers(&whole, 50., 7.));
        assert!(covers(&half, 99., 0.) && !covers(&half, 101., 0.));
    }

    #[test]
    fn a_curve_is_measured_by_distance() {
        // A quarter circle of radius 100 is 157.08 long. Half the taper's
        // height is left half way along it, at 45 degrees.
        let art = artwork(100., 20., r#"<path d="M0 0L100 10L0 20Z"/>"#);
        let mark = fitted(&art, uniform(), "M100 0A100 100 0 0 1 0 100", false, 20.);
        let on = |radius: f64, degrees: f64| {
            let (sin, cos) = degrees.to_radians().sin_cos();
            covers(&mark, radius * cos, radius * sin)
        };
        assert!(on(104.5, 45.) && on(95.5, 45.));
        assert!(!on(105.5, 45.) && !on(94.5, 45.));
        assert!(on(109.5, 0.5) && !on(100., 89.9 + 0.5));
    }

    #[test]
    fn a_corner_turns_the_artwork_column_about_the_vertex() {
        let art = artwork(100., 20., BOX);
        let mark = fitted(&art, uniform(), "M0 0H60V40", false, 12.);
        // The outside of the turn is round, as a round join is.
        assert!(covers(&mark, 64., -4.) && !covers(&mark, 65.5, -5.5));
        assert!(covers(&mark, 57., 3.) && covers(&mark, 30., 5.5) && covers(&mark, 65.5, 20.));
        assert!(!covers(&mark, 30., 6.5) && !covers(&mark, 60., 40.5));

        // A rail along the inside edge keeps its distance from the vertex
        // through the turn.
        let rail = artwork(100., 20., r#"<path d="M0 18H100V20H0Z"/>"#);
        let mark = fitted(&rail, uniform(), "M0 0H60V40", false, 12.);
        assert!(covers(&mark, 30., 5.4) && covers(&mark, 54.6, 20.));
        assert!(covers(&mark, 56.18, 3.82));
        assert!(!covers(&mark, 58., 2.) && !covers(&mark, 64., -4.));
    }

    #[test]
    fn repeated_stops_and_slice_cuts_charge_each_new_intersection() {
        let square = [(0., 0.), (4., 0.), (4., 2.), (0., 2.)].map(Point::from);
        // Three stops add six vertices per contour. A second copy cannot
        // spend the same allowance, even though each fits individually.
        let stops = [1., 2., 3.];
        let mut budget = Budget {
            points: POINTS - 11.,
            clips: 0.,
        };
        assert_eq!(split(&square, &stops, &mut budget).unwrap().len(), 10);
        assert_eq!(split(&square, &stops, &mut budget).unwrap_err(), TOO_MANY);

        let mut budget = Budget {
            points: POINTS - 3.,
            clips: 0.,
        };
        let middle = clip(&square, 1., true, &mut budget).unwrap();
        assert_eq!(clip(&middle, 3., false, &mut budget).unwrap_err(), TOO_MANY);
    }

    #[test]
    fn an_upright_edge_on_a_line_crosses_no_line() {
        let square = [
            Point::new(0.0, 0.0),
            Point::new(4.0, 0.0),
            Point::new(4.0, 2.0),
            Point::new(0.0, 2.0),
        ];
        // The right side lies on the second line.
        assert_eq!(
            split(&square, &[2.0, 4.0], &mut Budget::default()).unwrap(),
            [
                (0.0, 0.0),
                (2.0, 0.0),
                (4.0, 0.0),
                (4.0, 2.0),
                (2.0, 2.0),
                (0.0, 2.0)
            ]
            .map(Point::from)
        );
    }

    #[test]
    fn folded_artwork_adds_to_what_it_lands_on() {
        // A circle of radius 10 stroked 60 wide: the inner half of the
        // artwork crosses the center and lands on the far side.
        let art = artwork(100., 20., BOX);
        let circle = "M60 50A10 10 0 0 1 40 50A10 10 0 0 1 60 50";
        let mark = fitted(&art, uniform(), circle, true, 60.);
        for (x, y) in [(50., 50.), (55., 55.), (50., 65.), (88., 50.), (50., 11.)] {
            assert!(covers(&mark, x, y), "({x}, {y})");
        }
        assert!(!covers(&mark, 91., 50.) && !covers(&mark, 50., 9.));

        // A rail that lies wholly beyond the center draws a ring there.
        let rail = artwork(100., 20., r#"<path d="M0 16H100V20H0Z"/>"#);
        let mark = fitted(&rail, uniform(), circle, true, 60.);
        assert!(covers(&mark, 64., 50.) && covers(&mark, 50., 35.));
        assert!(!covers(&mark, 50., 50.) && !covers(&mark, 73., 50.));
    }

    /// Whether a column as wide as the stroke passes through a point as it
    /// travels along a run and turns about its corners. A full box marks
    /// exactly the points it passes.
    fn swept(frames: &[(Point, Vec2)], width: f64, point: Point) -> bool {
        frames.windows(2).any(|pair| {
            let ahead = |(at, heading): (Point, Vec2)| (point - at).dot(heading);
            ahead(pair[0]) * ahead(pair[1]) <= 0.0 && (point - pair[0].0).hypot() <= width / 2.0
        })
    }

    #[test]
    fn a_full_box_marks_what_its_column_sweeps() {
        let art = artwork(100., 20., BOX);
        for (run, width) in [
            // A closed bend of changing radius, folded all the way round.
            (
                "M100 60C130 60 140 80 140 100C140 120 130 140 100 140C70 140 60 120 60 100C60 80 70 60 100 60",
                120.,
            ),
            // Folds on one side and then on the other.
            ("M40 100C40 60 100 60 100 100S160 140 160 100", 90.),
            // A fold that begins and ends at once.
            ("M20 100H100A12 12 0 0 1 100 124H60", 40.),
            ("M30 150L100 100L40 40L160 60", 50.),
            ("M40 100H160H80", 30.),
            // A folded bend that runs into a corner.
            ("M20 60H80A10 10 0 0 1 90 70H150", 36.),
        ] {
            let mark = fitted(&art, uniform(), run, false, width);
            let trace = Trace::new(&path::curve(run).unwrap()).unwrap();
            let count = (trace.length / 0.02).ceil() as usize;
            let frames: Vec<(Point, Vec2)> = (0..=count)
                .map(|index| trace.at(trace.length * index as f64 / count as f64, true))
                .collect();
            let mut compared = 0;
            for row in 0..50 {
                for column in 0..50 {
                    let point = Point::new(column as f64 * 4.0 + 0.37, row as f64 * 4.0 + 0.61);
                    let expected = swept(&frames, width, point);
                    // Skip a point too near the edge of the mark to call.
                    let settled = [(0.15, 0.0), (-0.15, 0.0), (0.0, 0.15), (0.0, -0.15)]
                        .into_iter()
                        .all(|(dx, dy)| {
                            swept(&frames, width, point + Vec2::new(dx, dy)) == expected
                        });
                    if settled {
                        compared += 1;
                        assert_eq!(
                            covers(&mark, point.x, point.y),
                            expected,
                            "{run} at ({}, {})",
                            point.x,
                            point.y
                        );
                    }
                }
            }
            assert!(compared > 2000, "{run}: {compared}");
        }
    }

    #[test]
    fn a_hole_in_the_artwork_stays_open() {
        let ring = artwork(
            100.,
            20.,
            r#"<path fill-rule="evenodd" d="M0 0H100V20H0ZM40 5H60V15H40Z"/>"#,
        );
        let mark = fitted(&ring, uniform(), "M0 0H100", false, 20.);
        assert!(covers(&mark, 20., 0.) && covers(&mark, 50., 7.));
        assert!(!covers(&mark, 50., 0.) && !covers(&mark, 45., -4.));
        // The same subpaths fill the hole under the default rule.
        let solid = artwork(100., 20., r#"<path d="M0 0H100V20H0ZM40 5H60V15H40Z"/>"#);
        let mark = fitted(&solid, uniform(), "M0 0H100", false, 20.);
        assert!(covers(&mark, 50., 0.));
    }

    #[test]
    fn ink_outside_the_box_is_not_used() {
        let art = artwork(100., 20., r#"<path d="M-50 -30H150V50H-50Z"/>"#);
        let mark = fitted(&art, uniform(), "M0 0H100", false, 20.);
        assert!(covers(&mark, 50., 9.5) && !covers(&mark, 50., 10.5));
        assert!(!covers(&mark, -1., 0.) && !covers(&mark, 101., 0.));
    }

    #[test]
    fn deeply_nested_groups_inherit_fill_and_restore_it_for_siblings() {
        let body = format!(
            r#"<g xmlns:h="urn:host" h:fill="black" fill="none">{}<path d="M0 0H100V20H0Z"/>
               <path fill="black" d="M0 0H25V20H0Z"/>{}</g>
               <path d="M75 0H100V20H75Z"/>"#,
            "<g>".repeat(8192),
            "</g>".repeat(8192),
        );
        let art = artwork(100., 20., &body);
        let mark = fitted(&art, uniform(), "M0 0H100", false, 20.);
        assert!(covers(&mark, 10., 0.));
        assert!(!covers(&mark, 50., 0.));
        assert!(covers(&mark, 90., 0.));
    }

    #[test]
    fn scattered_copies_measure_from_the_authored_start() {
        let tip = artwork(20., 10., r#"<path d="M0 0H20V10H0Z"/>"#);
        let kind = || {
            Kind::Scatter(Scatter {
                pattern: Pattern {
                    spacing: 30.,
                    phase: 0.,
                    variation: Variation::default(),
                },
                orient: false,
                overlap: Overlap::Accumulate,
            })
        };
        let mark = fitted(&tip, kind(), "M0 0H100", false, 10.);
        for center in [0., 30., 60., 90.] {
            assert!(covers(&mark, center + 9., 4.) && covers(&mark, center - 9., -4.));
            assert!(!covers(&mark, center + 11., 0.) && !covers(&mark, center, 6.));
        }
        assert!(!covers(&mark, 120., 0.));
        // Moving the entire path also moves its original placement origin.
        let mark = fitted(&tip, kind(), "M50 0H130", false, 10.);
        assert!(covers(&mark, 50., 0.) && covers(&mark, 80., 0.) && covers(&mark, 110., 0.));
        assert!(!covers(&mark, 65., 0.) && !covers(&mark, 135., 0.));
        // A copy lands on the end of a piece when the spacing divides it.
        let mark = fitted(&tip, kind(), "M0 0H120", false, 20.);
        assert!(covers(&mark, 120., 9.) && covers(&mark, 139., 0.));
    }

    #[test]
    fn seeded_tip_keeps_its_size_and_turn_when_phase_or_spacing_crosses_a_period() {
        let piece = Piece {
            run: path::curve("M50 0V1200").unwrap(),
            lap: false,
        };
        // Follow copy 6, first as phase crosses one spacing, then as
        // spacing crosses half of the phase. The path faces straight down.
        for (phase, spacing) in [
            (95., 96.),
            (96., 96.),
            (97., 96.),
            (216., 107.),
            (216., 108.),
            (216., 109.),
        ] {
            let brush = Scatter {
                pattern: Pattern {
                    spacing,
                    phase,
                    variation: Variation::new(Some("1701"), 0.35, 66.).unwrap(),
                },
                orient: true,
                overlap: Overlap::Accumulate,
            };
            let mut copies = Vec::new();
            brush
                .place(
                    std::slice::from_ref(&piece),
                    [0., 1.],
                    [100., 60.],
                    40.,
                    |row| {
                        copies.extend(row);
                        Ok(())
                    },
                )
                .unwrap();
            let center = Point::new(50., phase + 6. * spacing);
            let copy = copies
                .into_iter()
                .find(|m| (*m * Point::new(50., 30.) - center).hypot() < 1e-8)
                .unwrap();
            // One tip height to the right of the artwork center. Seed 1701
            // gives this copy a 61.22246° turn and a 1.12127 scale.
            let axis = copy * Point::new(110., 30.) - center;
            assert!((axis - Vec2::new(-39.3114718312, 21.5916027935)).hypot() < 1e-8);
        }
    }

    #[test]
    fn seeded_subpaths_count_trimmed_runs_and_skip_empty_runs() {
        let brush = Scatter {
            pattern: Pattern {
                spacing: 30.,
                phase: 0.,
                variation: Variation::new(Some("1701"), 0.35, 66.).unwrap(),
            },
            orient: false,
            overlap: Overlap::Accumulate,
        };
        let select = |paths: &[&str], window| {
            let pieces: Vec<_> = paths
                .iter()
                .map(|data| Piece {
                    run: path::curve(data).unwrap(),
                    lap: false,
                })
                .collect();
            let mut copies = Vec::new();
            brush
                .place(&pieces, window, [10., 10.], 10., |row| {
                    copies.extend(row);
                    Ok(())
                })
                .unwrap();
            copies
        };
        let paths = ["M0 0H60", "M90 0H90", "M180 0H240"];
        let all = select(&paths, [0., 1.]);
        assert_eq!(all.len(), 6);
        assert_eq!(select(&[paths[0], paths[2]], [0., 1.]), all);
        assert_eq!(select(&paths, [0.5, 1.]), all[3..]);
        assert_ne!(select(&paths[2..], [0., 1.]), all[3..]);
    }

    #[test]
    fn scatter_trim_keeps_whole_tips_at_their_original_centers_and_tangents() {
        let art = artwork(20., 10., r#"<path d="M10 0H20V10H10Z"/>"#);
        let cut = |window, phase| {
            let kind = Kind::Scatter(Scatter {
                pattern: Pattern {
                    spacing: 60.,
                    phase,
                    variation: Variation::default(),
                },
                orient: true,
                overlap: Overlap::Accumulate,
            });
            let piece = Piece {
                run: path::curve("M0 0H60V60").unwrap(),
                lap: false,
            };
            mark(&art, &kind, &[piece], 10., window).unwrap()
        };
        // The corner is the last surviving center. Its tip still turns down
        // and extends beyond the cut. No new tip appears at the moving start.
        let mark = cut([0.25, 0.5], 0.);
        assert!(covers(&mark, 60., 8.));
        assert!(!covers(&mark, 68., 0.) && !covers(&mark, 34., 0.));
        assert!(cut([0.25, 0.48], 0.).is_empty());
        // Phase advances a slot into the same window.
        let mark = cut([0.25, 0.48], -20.);
        assert!(covers(&mark, 48., 0.) && !covers(&mark, 38., 0.));
    }

    #[test]
    fn compound_trim_selects_each_original_contour_without_bridging_the_lift() {
        let art = artwork(10., 10., r#"<path d="M0 0H10V10H0Z"/>"#);
        let kind = Kind::Scatter(Scatter {
            pattern: Pattern {
                spacing: 30.,
                phase: 0.,
                variation: Variation::default(),
            },
            orient: false,
            overlap: Overlap::Accumulate,
        });
        let paths = ["M0 0H80", "M200 0H320"].map(|data| Piece {
            run: path::curve(data).unwrap(),
            lap: false,
        });
        let select = |window| mark(&art, &kind, &paths, 10., window).unwrap();
        // 50..110 along the compound path covers 50..80 and 0..30.
        let mark = select([0.25, 0.55]);
        assert!(covers(&mark, 60., 0.) && covers(&mark, 200., 0.) && covers(&mark, 230., 0.));
        assert!(!covers(&mark, 50., 0.) && !covers(&mark, 210., 0.));
        assert!(!covers(&select([0., 0.4]), 200., 0.));
        let mark = select([0.5, 0.65]);
        assert!(covers(&mark, 230., 0.) && !covers(&mark, 220., 0.));
    }

    #[test]
    fn scatter_window_through_the_seam_keeps_original_corner_slots() {
        let art = artwork(10., 10., r#"<path d="M0 0H10V10H0Z"/>"#);
        let kind = Kind::Scatter(Scatter {
            pattern: Pattern {
                spacing: 40.,
                phase: 0.,
                variation: Variation::default(),
            },
            orient: false,
            overlap: Overlap::Accumulate,
        });
        let piece = Piece {
            run: path::curve("M0 0H40V40H0V0").unwrap(),
            lap: true,
        };
        let mark = mark(&art, &kind, &[piece], 10., [0.70, 1.125]).unwrap();
        assert!(covers(&mark, 0., 40.) && covers(&mark, 0., 0.));
        assert!(!covers(&mark, 40., 0.) && !covers(&mark, 40., 40.));
    }

    #[test]
    fn oriented_copies_face_the_way_the_contour_leaves() {
        // A tip that inks only its leading half.
        let tip = artwork(20., 10., r#"<path d="M10 0H20V10H10Z"/>"#);
        let facing = |orient| {
            let kind = Kind::Scatter(Scatter {
                pattern: Pattern {
                    spacing: 60.,
                    phase: 0.,
                    variation: Variation::default(),
                },
                orient,
                overlap: Overlap::Accumulate,
            });
            fitted(&tip, kind, "M0 0H60V60", false, 10.)
        };
        let upright = facing(false);
        assert!(covers(&upright, 65., 0.) && !covers(&upright, 60., 8.));
        let turned = facing(true);
        assert!(covers(&turned, 5., 0.) && covers(&turned, 60., 8.) && !covers(&turned, 68., 0.));
        // The last copy sits on the end and faces the way it arrived.
        assert!(covers(&turned, 60., 68.));
    }

    #[test]
    fn a_closed_lap_places_no_second_copy_on_its_seam() {
        let tip = artwork(20., 10., r#"<path d="M10 0H20V10H10Z"/>"#);
        let kind = || {
            Kind::Scatter(Scatter {
                pattern: Pattern {
                    spacing: 40.,
                    phase: 0.,
                    variation: Variation::default(),
                },
                orient: true,
                overlap: Overlap::Accumulate,
            })
        };
        let mark = fitted(&tip, kind(), "M0 0H40V40H0V0", true, 10.);
        // The copy at the seam faces along the first edge only.
        assert!(covers(&mark, 5., 0.) && !covers(&mark, 2., -8.));
        assert!(covers(&mark, 40., 5.) && covers(&mark, 35., 40.) && covers(&mark, 0., 35.));
        // The same run left open ends with a copy that faces the way it came.
        let mark = fitted(&tip, kind(), "M0 0H40V40H0V0", false, 10.);
        assert!(covers(&mark, 2., -8.));
    }

    #[test]
    fn artwork_outside_the_profile_is_reported() {
        let svg = |body: &str| {
            Art::parse(&format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">{body}</svg>"#
            ))
        };
        for body in [
            r#"<path transform="scale(2)" d="M0 0H5V5H0Z"/>"#,
            r#"<g opacity="0.5"><path d="M0 0H5V5H0Z"/></g>"#,
            r##"<path stroke="#000000" d="M0 0H5V5H0Z"/>"##,
            r##"<g stroke="#000000"><path d="M0 0H5V5H0Z"/></g>"##,
            r#"<path fill="url(#ramp)" d="M0 0H5V5H0Z"/>"#,
            r#"<path style="fill:#000" d="M0 0H5V5H0Z"/>"#,
            r#"<path visibility="hidden" d="M0 0H5V5H0Z"/>"#,
            r#"<path fill-rule="winding" d="M0 0H5V5H0Z"/>"#,
            r#"<path d="M0 0H5V5H0Z"><animate/></path>"#,
            r#"<path/>"#,
            r#"<path d="M0 0H5V5H0ZX"/>"#,
            r#"<rect width="5" height="5"/>"#,
            r#"<svg><path d="M0 0H5V5H0Z"/></svg>"#,
            r#"<path xmlns="urn:example" d="M0 0H5V5H0Z"/>"#,
        ] {
            assert!(svg(body).is_err(), "{body}");
        }
        for document in [
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="0 0 20 20"/>"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"/>"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10px" height="10"/>"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="0" height="10"/>"#,
            r#"<svg width="10" height="10"/>"#,
            r#"<?xml-stylesheet href="a.css"?><svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"/>"#,
            r#"<!DOCTYPE svg><svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"/>"#,
        ] {
            assert!(Art::parse(document).is_err(), "{document}");
        }

        // A group passes its fill to its paths, and unfilled paths ink nothing.
        let unfilled = svg(r#"<title>Tip</title><g fill="none"><path d="M0 0H5V5H0Z"/></g>"#);
        assert!(unfilled.unwrap().contours.is_empty());
        let filled = svg(r##"<g fill="none"><path fill="#102030" d="M0 0H5V5H0Z"/></g>"##);
        assert_eq!(filled.unwrap().contours.len(), 1);
        // An open subpath fills as if closed, and a bare line inks nothing.
        let open = svg(r#"<path d="M0 0H5V5"/><path d="M6 6H9"/>"#).unwrap();
        assert_eq!(open.contours.len(), 1);
    }
}
