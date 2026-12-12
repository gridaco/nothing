//! Brushed strokes: artwork laid along each piece of contour a stroke keeps.
//!
//! Trim selects the pieces first. A brush then replaces the band, caps and
//! joins of every piece with artwork, so the ends of the mark are the ends
//! of the artwork. The mark is one filled outline in the shape's
//! coordinates. Its parts overlap freely and add up under the nonzero rule.
use super::{Contour, Result, attachment, boolean, path, trim, value};
use crate::Context;
use kurbo::{Affine, BezPath, ParamCurve, ParamCurveArclen, PathEl, PathSeg, Point, Shape, Vec2};
use linesweeper::{BinaryOp, FillRule, binary_op, topology::Topology};
use roxmltree::{Document, Node};
use std::{f64::consts::PI, fmt::Write};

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
const COPIES: f64 = 65_536.0;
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
        let doc = Document::parse(source).map_err(|error| {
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
            root.attribute(name)
                .ok_or_else(|| format!("brush artwork needs an explicit {name}"))?
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite() && *value > 0.0)
                .ok_or_else(|| format!("brush artwork {name} must be a positive number"))
        };
        let (width, height) = (dimension("width")?, dimension("height")?);
        if let Some(view) = root.attribute("viewBox") {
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
fn read_ink(node: Node, mut presentation: Presentation, ink: &mut BezPath) -> Reading<()> {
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
        if node.has_attribute(name) {
            return Err(format!("brush artwork cannot use {name} on <{tag}>"));
        }
    }
    for name in ["opacity", "fill-opacity"] {
        if let Some(value) = node.attribute(name)
            && !value.trim().parse::<f64>().is_ok_and(|value| value >= 1.0)
        {
            return Err(format!(
                "brush artwork needs opaque ink, found {name} on <{tag}>"
            ));
        }
    }
    if let Some(fill) = node.attribute("fill").map(str::trim) {
        if fill.starts_with("url(") {
            return Err("brush artwork cannot fill with a paint server".into());
        }
        presentation.filled = fill != "none";
    }
    if let Some(stroke) = node.attribute("stroke").map(str::trim) {
        presentation.stroked = stroke != "none";
    }
    match node.attribute("fill-rule").map(str::trim) {
        None => {}
        Some("nonzero") => presentation.evenodd = false,
        Some("evenodd") => presentation.evenodd = true,
        Some(other) => return Err(format!("unknown brush artwork fill-rule {other}")),
    }
    for child in node.children().filter(Node::is_element) {
        let name = child.tag_name().name();
        let known = child.tag_name().namespace() == Some(SVG);
        match name {
            "title" | "desc" | "metadata" if known => {}
            "g" | "path" if known && tag != "path" => read_ink(child, presentation, ink)?,
            _ => return Err(format!("unsupported brush artwork element <{name}>")),
        }
    }
    if tag != "path" {
        return Ok(());
    }
    if presentation.stroked {
        return Err("brush artwork is read from fills, found a stroked path".into());
    }
    if !presentation.filled {
        return Ok(());
    }
    let data = node.attribute("d").ok_or("brush artwork path needs d")?;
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
    /// One copy of the artwork spans each piece.
    Stretch,
    /// Copies of the artwork sit at a fixed distance along each piece.
    Scatter { spacing: f64, orient: bool },
}

/// One contour a stroke keeps after trim, as an open run from its start to
/// its end.
pub(super) struct Piece {
    run: BezPath,
    /// A whole lap of a closed contour, whose two ends are one point.
    lap: bool,
}

/// The pieces of a contour that a stroke keeps. A closed contour kept whole
/// is one lap that begins where the trim starts and is left open there.
pub(super) fn pieces(
    ctx: &Context,
    stroke: Node,
    contour: &Contour,
    cut: Option<Node>,
) -> Result<Vec<Piece>> {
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
        // A piece that runs on past its own start is Level 2.
        if end - start > 1.0 + 1e-9 {
            return Err(ctx.error(
                node,
                "preview does not draw a brushed span of more than one lap",
            ));
        }
        let seam = start.rem_euclid(1.0);
        if start < end && trim::covers_full_turn(start, end) && seam > 0.0 {
            curve = trim::lap(&curve, seam).map_err(|message| ctx.error(node, message))?;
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

/// Path data for the coverage of a brushed stroke, or nothing when it has
/// no ink.
pub(super) fn coverage(
    ctx: &mut Context,
    brush: Node,
    pieces: &[Piece],
    width: f64,
) -> Result<String> {
    // Protected ends are Level 2, which N4 draws.
    let sliced = brush.has_attribute("slice")
        || brush
            .children()
            .any(|n| n.has_tag_name("animate") && n.attribute("attributeName") == Some("slice"));
    if sliced {
        return Err(ctx.error(brush, "preview does not draw protected ends"));
    }
    let kind = match value(ctx, brush, "type", "")?.as_str() {
        "stretch" => Kind::Stretch,
        "scatter" => {
            if !brush.has_attribute("spacing") {
                return Err(ctx.error(brush, "a scatter brush needs spacing"));
            }
            let spacing = ctx.required(brush, "spacing")?;
            let orient = match value(ctx, brush, "orient", "none")?.as_str() {
                "auto" => true,
                "none" => false,
                _ => return Err(ctx.error(brush, "unknown brush orient")),
            };
            Kind::Scatter { spacing, orient }
        }
        _ => return Err(ctx.error(brush, "unknown brush type")),
    };
    let art = Art::parse(&ctx.read_artwork(brush)?).map_err(|error| ctx.error(brush, &error))?;
    let polygons = mark(&art, &kind, pieces, width).map_err(|error| ctx.error(brush, &error))?;
    let mut data = String::new();
    for polygon in &polygons {
        for (index, point) in polygon.iter().enumerate() {
            let command = if index == 0 { 'M' } else { 'L' };
            write!(data, "{command}{} {}", rounded(point.x), rounded(point.y)).unwrap();
        }
        data.push('Z');
    }
    Ok(data)
}

/// Four decimals keep a long outline readable and well inside its tolerance.
fn rounded(value: f64) -> f64 {
    let value = (value * 1e4).round() / 1e4;
    if value == 0.0 { 0.0 } else { value }
}

/// Closed polygons whose nonzero union is the mark.
fn mark(art: &Art, kind: &Kind, pieces: &[Piece], width: f64) -> Reading<Vec<Polygon>> {
    let mut out = Vec::new();
    if width <= 0.0 || art.contours.is_empty() {
        return Ok(out);
    }
    let mut budget = Budget::default();
    for piece in pieces {
        if !piece.run.is_finite() {
            return Err("brushed contour exceeds preview precision".into());
        }
        let Some(trace) = Trace::new(&piece.run) else {
            continue;
        };
        if !trace.length.is_finite() {
            return Err("brushed contour exceeds preview precision".into());
        }
        match *kind {
            Kind::Stretch => stretch(&mut out, art, &trace, width, &mut budget)?,
            Kind::Scatter { spacing, orient } => {
                let place = (spacing, orient);
                scatter(&mut out, art, &trace, piece.lap, width, place, &mut budget)?;
            }
        }
    }
    if out.iter().flatten().any(|point| !point.is_finite()) {
        return Err("brushed stroke exceeds preview precision".into());
    }
    Ok(out)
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
        let cells = ((rough / STEP * 4.0).ceil() as usize).clamp(8, 4096);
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
        let leg = &self.legs[index];
        let t = leg.parameter(distance - leg.offset);
        (leg.curve.eval(t), unit(attachment::heading(leg.curve, t)))
    }
}

/// A place where the contour's direction jumps.
struct Corner {
    at: f64,
    vertex: Point,
    before: Vec2,
    after: Vec2,
    turn: f64,
}

fn corners(trace: &Trace) -> Vec<Corner> {
    let mut corners = Vec::new();
    for pair in trace.legs.windows(2) {
        let before = unit(attachment::heading(pair[0].curve, 1.0));
        let after = unit(attachment::heading(pair[1].curve, 0.0));
        let (cross, dot) = (before.cross(after), before.dot(after));
        // A contour that doubles back has no side to turn toward. Read it
        // as a clockwise half turn.
        let turn = if dot < 0.0 && cross.abs() <= 1e-9 {
            PI
        } else {
            cross.atan2(dot)
        };
        if turn.abs() > CORNER {
            corners.push(Corner {
                at: pair[1].offset,
                vertex: pair[1].curve.start(),
                before,
                after,
                turn,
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
fn sections(trace: &Trace, from: f64, to: f64, width: f64) -> Vec<Section> {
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
    out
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
    fn new(sections: &[Section], along: f64, across: f64, height: f64, sign: f64) -> Option<Self> {
        let own = |section: &Section| {
            section
                .fold
                .filter(|[first, _]| (*first > 0.0) == (sign > 0.0))
        };
        if !sections.iter().any(|section| own(section).is_some()) {
            return None;
        }
        let middle = height / 2.0;
        let away = middle + sign * height;
        let line = |offset: f64| middle + offset / across;
        let (mut edges, mut lines) = (Vec::new(), Vec::new());
        for index in 0..=sections.len() {
            let before = index.checked_sub(1).map(|index| &sections[index]);
            let after = sections.get(index);
            let at = after.map_or_else(|| sections[index - 1].to, |section| section.from) / along;
            let folds = (before.and_then(own), after.and_then(own));
            // Where a bend begins or ends at once, so does its fold. The
            // line leaves the artwork across a sliver of the unfolded slab.
            if let ((None, Some(_)), Some(slab)) = (folds, before) {
                edges.push(at - (slab.to - slab.from) / along * RAMP);
                lines.push(away);
            }
            edges.push(at);
            lines.push(match folds {
                (Some([_, before]), Some([after, _])) => line((before + after) / 2.0),
                (Some([_, only]), None) | (None, Some([only, _])) => line(only),
                (None, None) => away,
            });
            if let ((Some(_), None), Some(slab)) = (folds, after) {
                edges.push(at + (slab.to - slab.from) / along * RAMP);
                lines.push(away);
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
    fn part(&self, polygon: &[Point], near: bool) -> Polygon {
        let polygon = split(polygon, &self.edges[1..self.edges.len() - 1]);
        let facing = if near { self.sign } else { -self.sign };
        // The line is straight between its edges and so is every edge of
        // the polygon, so the side changes evenly along each one.
        let sides: Vec<f64> = polygon
            .iter()
            .map(|point| (self.at(point.x) - point.y) * facing)
            .collect();
        if sides.iter().all(|side| *side >= 0.0) {
            return polygon;
        }
        let mut kept: Vec<(Point, bool)> = Vec::new();
        for (index, a) in polygon.iter().enumerate() {
            let next = (index + 1) % polygon.len();
            let (b, from, to) = (polygon[next], sides[index], sides[next]);
            if (from >= 0.0) != (to >= 0.0) {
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
                let line = passed.map(|edge| Point::new(self.edges[edge], self.lines[edge]));
                if point.x <= next.x {
                    out.extend(line);
                } else {
                    out.extend(line.rev());
                }
            }
        }
        out
    }
}

/// Fit one copy of the artwork to the run.
///
/// Artwork x maps to distance: x over the artwork width is the fraction of
/// the run's length. Artwork y maps to a signed offset along the normal,
/// scaled so the artwork height spans `width`. The normal is the direction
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
    width: f64,
    budget: &mut Budget,
) -> Reading<()> {
    let along = trace.length / art.width;
    let across = width / art.height;
    let scale = along.max(across);
    let corners = corners(trace);
    // Each run between corners clips every outline point, and each run
    // keeps a section for each STEP of its length.
    let runs = corners.len() as f64 + 1.0;
    let steps = trace.length / STEP + runs;
    budget.afford(art.estimate(scale).0 + steps)?;
    let polygons = art.polygons(CHORD / scale, Some(STEP / scale));
    let points: f64 = polygons.iter().map(|polygon| polygon.len() as f64).sum();
    budget.spend(points + steps, points * runs)?;
    let offset = |y: f64| (y - art.height / 2.0) * across;
    let place =
        |at: Point, tangent: Vec2, y: f64| at + Vec2::new(-tangent.y, tangent.x) * offset(y);
    // The path of a column point as the column turns about a corner, from
    // one share of the turn to another.
    let sweep = |corner: &Corner, offset: f64, from: f64, to: f64| -> Polygon {
        if offset == 0.0 {
            return vec![corner.vertex];
        }
        let steps =
            ((corner.turn.abs() / (8.0 * CHORD / offset.abs()).sqrt()).ceil() as usize).max(1);
        let normal = Vec2::new(-corner.before.y, corner.before.x);
        (0..=steps)
            .map(|step| {
                let share = from + (to - from) * step as f64 / steps as f64;
                let (sin, cos) = (corner.turn * share).sin_cos();
                corner.vertex
                    + Vec2::new(
                        normal.x * cos - normal.y * sin,
                        normal.x * sin + normal.y * cos,
                    ) * offset
            })
            .collect()
    };

    // Between corners the fit is smooth. Cut the artwork into one slab per
    // smooth run so that no outline edge bridges a corner.
    let mut cuts = vec![0.0];
    cuts.extend(corners.iter().map(|corner| corner.at));
    cuts.push(trace.length);
    for (run, ends) in cuts.windows(2).enumerate() {
        let entering = run.checked_sub(1).map(|index| &corners[index]);
        let leaving = corners.get(run);
        let (low, high) = (ends[0] / along, ends[1] / along);
        let fit = |out: &mut Vec<Polygon>, points: &[Point], reverse: bool| {
            if points.len() < 3 {
                return;
            }
            let mut mapped: Polygon = Vec::with_capacity(points.len());
            for (index, point) in points.iter().enumerate() {
                // The corner whose column this vertex lies on, and the
                // shares of its turn at this run's side and at the other.
                let (corner, home, away) = match (entering, leaving) {
                    (Some(corner), _) if point.x <= low => (corner, 1.0, 0.0),
                    (_, Some(corner)) if point.x >= high => (corner, 0.0, 1.0),
                    _ => {
                        let (at, tangent) = trace.at(point.x * along, true);
                        mapped.push(place(at, tangent, point.y));
                        continue;
                    }
                };
                let facing = if home == 0.0 {
                    corner.before
                } else {
                    corner.after
                };
                mapped.push(place(corner.vertex, facing, point.y));
                let next = points[(index + 1) % points.len()];
                if (home == 0.0 && next.x < high) || (home == 1.0 && next.x > low) {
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
                    let mut sector = sweep(corner, from, home, away);
                    sector.extend(sweep(corner, to, away, home));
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
        };

        let sections = sections(trace, ends[0], ends[1], width);
        let seams: Vec<f64> = sections[1..]
            .iter()
            .map(|section| section.from / along)
            .collect();
        let folds: Vec<Fold> = [1.0, -1.0]
            .into_iter()
            .filter_map(|sign| Fold::new(&sections, along, across, art.height, sign))
            .collect();
        for polygon in &polygons {
            // A vertex at every seam keeps the fitted edges short where
            // the run bends.
            let whole = split(&clip(&clip(polygon, low, true), high, false), &seams);
            if whole.len() < 3 {
                continue;
            }
            // Beyond a fold the fit turns the artwork over. Reverse that
            // part so it adds to what it lands on.
            let mut body = whole.clone();
            for fold in &folds {
                fit(out, &fold.part(&whole, false), true);
                body = fold.part(&body, true);
            }
            fit(out, &body, false);
        }
    }
    Ok(())
}

/// Place copies of the artwork along the run, `spacing` apart from its
/// start. Each copy is scaled so its height equals `width` and centered on
/// the contour. A whole lap of a closed contour ends where it starts, so no
/// second copy lands on its seam.
fn scatter(
    out: &mut Vec<Polygon>,
    art: &Art,
    trace: &Trace,
    lap: bool,
    width: f64,
    (spacing, orient): (f64, bool),
    budget: &mut Budget,
) -> Reading<()> {
    let count = (trace.length / spacing * (1.0 + 1e-5)).floor();
    if count >= COPIES {
        return Err("brush spacing places too many copies for the preview".into());
    }
    let scale = width / art.height;
    // Every copy keeps all the artwork's points.
    budget.afford((count + 1.0) * art.estimate(scale).1)?;
    let polygons = art.polygons(CHORD / scale, None);
    let points: f64 = polygons.iter().map(|polygon| polygon.len() as f64).sum();
    budget.spend((count + 1.0) * points, 0.0)?;
    for index in 0..=count as usize {
        let distance = (index as f64 * spacing).min(trace.length);
        if lap && index > 0 && distance > trace.length - spacing * 1e-5 {
            break;
        }
        // At a corner a copy faces the way the contour leaves it.
        let (at, leaving) = trace.at(distance, true);
        let mut placed = Affine::translate(at.to_vec2());
        if orient {
            placed *= Affine::rotate(leaving.y.atan2(leaving.x));
        }
        placed *= Affine::scale(scale);
        placed *= Affine::translate((-art.width / 2.0, -art.height / 2.0));
        out.extend(
            polygons
                .iter()
                .map(|polygon| polygon.iter().map(|point| placed * *point).collect()),
        );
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
fn clip(polygon: &[Point], edge: f64, keep_greater: bool) -> Polygon {
    let inside = |point: &Point| {
        if keep_greater {
            point.x >= edge
        } else {
            point.x <= edge
        }
    };
    if polygon.iter().all(inside) {
        return polygon.to_vec();
    }
    let mut out = Vec::new();
    for (index, a) in polygon.iter().enumerate() {
        let b = &polygon[(index + 1) % polygon.len()];
        if inside(a) != inside(b) {
            let t = (edge - a.x) / (b.x - a.x);
            out.push(Point::new(edge, a.y + (b.y - a.y) * t));
        }
        if inside(b) {
            out.push(*b);
        }
    }
    out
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
fn split(polygon: &[Point], lines: &[f64]) -> Polygon {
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
        let cut = |line: &f64| Point::new(*line, a.y + (b.y - a.y) * (*line - a.x) / (b.x - a.x));
        if a.x < b.x {
            out.extend(crossed.iter().map(cut));
        } else {
            out.extend(crossed.iter().rev().map(cut));
        }
    }
    out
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

    fn fitted(art: &Art, kind: Kind, run: &str, lap: bool, width: f64) -> Vec<Polygon> {
        let piece = Piece {
            run: path::curve(run).unwrap(),
            lap,
        };
        mark(art, &kind, &[piece], width).unwrap()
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
    fn a_full_box_paints_the_plain_band_with_butt_ends() {
        let art = artwork(100., 20., BOX);
        let mark = fitted(&art, Kind::Stretch, "M10 30H210", false, 12.);
        assert!(covers(&mark, 110., 35.5) && covers(&mark, 110., 24.5));
        assert!(!covers(&mark, 110., 36.5) && !covers(&mark, 110., 23.5));
        assert!(covers(&mark, 10.5, 30.) && covers(&mark, 209.5, 30.));
        assert!(!covers(&mark, 9.5, 30.) && !covers(&mark, 210.5, 30.));
    }

    #[test]
    fn the_whole_artwork_is_fitted_to_the_piece() {
        // A taper from the full height at its start to a point at its end.
        let art = artwork(100., 20., r#"<path d="M0 0L100 10L0 20Z"/>"#);
        let half = fitted(&art, Kind::Stretch, "M0 0H100", false, 20.);
        let whole = fitted(&art, Kind::Stretch, "M0 0H200", false, 20.);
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
        let mark = fitted(
            &art,
            Kind::Stretch,
            "M100 0A100 100 0 0 1 0 100",
            false,
            20.,
        );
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
        let mark = fitted(&art, Kind::Stretch, "M0 0H60V40", false, 12.);
        // The outside of the turn is round, as a round join is.
        assert!(covers(&mark, 64., -4.) && !covers(&mark, 65.5, -5.5));
        assert!(covers(&mark, 57., 3.) && covers(&mark, 30., 5.5) && covers(&mark, 65.5, 20.));
        assert!(!covers(&mark, 30., 6.5) && !covers(&mark, 60., 40.5));

        // A rail along the inside edge keeps its distance from the vertex
        // through the turn.
        let rail = artwork(100., 20., r#"<path d="M0 18H100V20H0Z"/>"#);
        let mark = fitted(&rail, Kind::Stretch, "M0 0H60V40", false, 12.);
        assert!(covers(&mark, 30., 5.4) && covers(&mark, 54.6, 20.));
        assert!(covers(&mark, 56.18, 3.82));
        assert!(!covers(&mark, 58., 2.) && !covers(&mark, 64., -4.));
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
            split(&square, &[2.0, 4.0]),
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
        let mark = fitted(&art, Kind::Stretch, circle, true, 60.);
        for (x, y) in [(50., 50.), (55., 55.), (50., 65.), (88., 50.), (50., 11.)] {
            assert!(covers(&mark, x, y), "({x}, {y})");
        }
        assert!(!covers(&mark, 91., 50.) && !covers(&mark, 50., 9.));

        // A rail that lies wholly beyond the center draws a ring there.
        let rail = artwork(100., 20., r#"<path d="M0 16H100V20H0Z"/>"#);
        let mark = fitted(&rail, Kind::Stretch, circle, true, 60.);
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
            let mark = fitted(&art, Kind::Stretch, run, false, width);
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
        let mark = fitted(&ring, Kind::Stretch, "M0 0H100", false, 20.);
        assert!(covers(&mark, 20., 0.) && covers(&mark, 50., 7.));
        assert!(!covers(&mark, 50., 0.) && !covers(&mark, 45., -4.));
        // The same subpaths fill the hole under the default rule.
        let solid = artwork(100., 20., r#"<path d="M0 0H100V20H0ZM40 5H60V15H40Z"/>"#);
        let mark = fitted(&solid, Kind::Stretch, "M0 0H100", false, 20.);
        assert!(covers(&mark, 50., 0.));
    }

    #[test]
    fn ink_outside_the_box_is_not_used() {
        let art = artwork(100., 20., r#"<path d="M-50 -30H150V50H-50Z"/>"#);
        let mark = fitted(&art, Kind::Stretch, "M0 0H100", false, 20.);
        assert!(covers(&mark, 50., 9.5) && !covers(&mark, 50., 10.5));
        assert!(!covers(&mark, -1., 0.) && !covers(&mark, 101., 0.));
    }

    #[test]
    fn scattered_copies_start_at_the_start_of_the_piece() {
        let tip = artwork(20., 10., r#"<path d="M0 0H20V10H0Z"/>"#);
        let kind = || Kind::Scatter {
            spacing: 30.,
            orient: false,
        };
        let mark = fitted(&tip, kind(), "M0 0H100", false, 10.);
        for center in [0., 30., 60., 90.] {
            assert!(covers(&mark, center + 9., 4.) && covers(&mark, center - 9., -4.));
            assert!(!covers(&mark, center + 11., 0.) && !covers(&mark, center, 6.));
        }
        assert!(!covers(&mark, 120., 0.));
        // A piece that starts later carries its copies with it.
        let mark = fitted(&tip, kind(), "M50 0H130", false, 10.);
        assert!(covers(&mark, 50., 0.) && covers(&mark, 80., 0.) && covers(&mark, 110., 0.));
        assert!(!covers(&mark, 65., 0.) && !covers(&mark, 135., 0.));
        // A copy lands on the end of a piece when the spacing divides it.
        let mark = fitted(&tip, kind(), "M0 0H120", false, 20.);
        assert!(covers(&mark, 120., 9.) && covers(&mark, 139., 0.));
    }

    #[test]
    fn oriented_copies_face_the_way_the_contour_leaves() {
        // A tip that inks only its leading half.
        let tip = artwork(20., 10., r#"<path d="M10 0H20V10H10Z"/>"#);
        let facing = |orient| {
            let kind = Kind::Scatter {
                spacing: 60.,
                orient,
            };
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
        let kind = || Kind::Scatter {
            spacing: 40.,
            orient: true,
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
