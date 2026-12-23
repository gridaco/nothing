//! One copy of the artwork, bent along a contour.
use super::{
    artwork::Art,
    contour::{Corner, Section, corners, sections},
    fit::{CHORD, Fit, STEP},
    polygons::{Budget, cut_runs, polygon_points, split, straighten},
    strips,
};
use anyhow::Result;
use nothing_picture::Piece;
use skia_safe::{ContourMeasure, Path, PathBuilder, Point};

/// Share of a slab over which a fold that ends at once leaves the artwork.
const RAMP: f32 = 1e-3;

/// The line in the artwork beyond which a run's bends turn the artwork
/// over, on one side of the center line. Its image is the path of the points
/// where neighboring normals meet.
struct Fold {
    /// Artwork x where the line changes direction, each past the one before.
    edges: Vec<f32>,
    /// Artwork y of the line at each edge. Where the run does not fold on
    /// this side the line runs outside the artwork box.
    lines: Vec<f32>,
    /// Which side of the center line it lies on.
    sign: f32,
}

impl Fold {
    fn new(sections: &[Section], fit: &Fit<'_>, sign: f32) -> Option<Self> {
        let own = |section: &Section| {
            section
                .fold
                .filter(|[first, _]| (*first > 0.) == (sign > 0.))
        };
        if !sections.iter().any(|section| own(section).is_some()) {
            return None;
        }
        let height = fit.size[1];
        let middle = height / 2.;
        let away = middle + sign * height;
        // The artwork y that lies `offset` from the contour at a distance.
        // Where the mark has no width nothing folds.
        let line = |offset: f32, distance: f32| {
            let width = fit.width(distance);
            if width > 0. {
                (middle + offset * height / width).clamp(-height, 2. * height)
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
                (Some([_, before]), Some([after, _])) => line((before + after) / 2., distance),
                (Some([_, only]), None) | (None, Some([only, _])) => line(only, distance),
                (None, None) => away,
            });
            if let ((Some(_), None), Some(slab)) = (folds, after) {
                edges.push(at + (fit.x(slab.to) - fit.x(slab.from)) * RAMP);
                lines.push(away);
            }
        }
        // Far along the artwork a ramp is shorter than the spacing of the
        // values that hold it, and would have no width. Keep each edge past
        // the one before it, so the line has one value at every x.
        for index in 1..edges.len() {
            if edges[index] <= edges[index - 1] {
                edges[index] = edges[index - 1].next_up();
            }
        }
        Some(Self { edges, lines, sign })
    }

    fn at(&self, x: f32) -> f32 {
        let last = self.edges.len() - 1;
        let slab = self.edges.partition_point(|edge| *edge <= x).clamp(1, last) - 1;
        let width = self.edges[slab + 1] - self.edges[slab];
        let within = if width > 0. {
            ((x - self.edges[slab]) / width).clamp(0., 1.)
        } else {
            0.
        };
        self.lines[slab] + (self.lines[slab + 1] - self.lines[slab]) * within
    }

    /// The part of a closed polygon on the near side of the line, where the
    /// contour runs, or on the far side.
    fn part(&self, polygon: &[Point], near: bool, budget: &mut Budget) -> Result<Vec<Point>> {
        let polygon = split(polygon, &self.edges[1..self.edges.len() - 1], budget)?;
        let facing = if near { self.sign } else { -self.sign };
        // The line is straight between its edges and so is every edge of
        // the polygon, so the side changes evenly along each one.
        let sides: Vec<f32> = polygon
            .iter()
            .map(|point| (self.at(point.x) - point.y) * facing)
            .collect();
        if sides.iter().all(|side| *side >= 0.) {
            return Ok(polygon);
        }
        let mut kept: Vec<(Point, bool)> = Vec::new();
        for (index, a) in polygon.iter().enumerate() {
            let next = (index + 1) % polygon.len();
            let (b, from, to) = (polygon[next], sides[index], sides[next]);
            if (from >= 0.) != (to >= 0.) {
                budget.spend(1., 0.)?;
                let share = from / (from - to);
                kept.push((
                    Point::new(a.x + (b.x - a.x) * share, a.y + (b.y - a.y) * share),
                    true,
                ));
            }
            if to >= 0. {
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

/// Project the edges inside a collapsed slab onto the artwork's y axis.
/// The runs on either side already sweep their end columns, including
/// ink spanning the slab. Any additional ink must meet an outline edge
/// strictly inside it. Ignore the cuts themselves since they can connect
/// disjoint parts of a clipped polygon.
fn projected_ink(slab: &[Vec<Point>], low: f32, high: f32) -> Vec<[f32; 2]> {
    let mut spans = Vec::new();
    for polygon in slab {
        for (index, a) in polygon.iter().enumerate() {
            let b = polygon[(index + 1) % polygon.len()];
            if a.y != b.y && a.x.max(b.x) > low && a.x.min(b.x) < high {
                spans.push([a.y.min(b.y), a.y.max(b.y)]);
            }
        }
    }
    spans.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]));
    let mut merged: Vec<[f32; 2]> = Vec::new();
    for [from, to] in spans {
        if let Some(last) = merged.last_mut()
            && from <= last[1]
        {
            last[1] = last[1].max(to);
        } else {
            merged.push([from, to]);
        }
    }
    merged
}

/// Fit one copy of the artwork to the contour.
///
/// Artwork x maps to distance: x / artwork width is the fraction of the
/// contour's length. Artwork y maps to a signed offset along the normal,
/// scaled so the artwork height spans the width there. The normal is the tangent
/// turned a quarter turn from +x toward +y, so a straight contour along +x
/// reproduces the artwork. Coverage is the image of the ink: where a tight
/// bend folds the artwork over itself the folded part still counts. A
/// corner is the limit of a round bend, so the artwork column at the corner
/// turns about the vertex.
///
/// The parts of the mark overlap and never merely share an edge. A fill
/// loses coverage along an edge that two parts share, and more where many
/// parts meet at one point.
pub(super) fn stretch(
    out: &mut PathBuilder,
    art: &Art,
    outline: &Path,
    contour: &ContourMeasure,
    fit: &Fit<'_>,
    budget: &mut Budget,
    tonal: bool,
) -> Result<Option<Piece>> {
    let length = contour.length();
    let stride = STEP / fit.scale();
    let corners = corners(contour, fit);
    // Each run keeps a section for each STEP of its length.
    let points = polygon_points(outline, stride, true);
    let runs = corners.len() as f64 + 1.;
    budget.spend(points + f64::from(length / STEP) + runs, 0.)?;
    let mut polygons = art.polygons(outline, stride, true);
    if let Some(window) = fit.reveal {
        // Resolve the cut in artwork space. A later pass at a crossing
        // cannot fill the empty channels in an earlier one. Tone limits
        // are applied to the texture, so its footprint uses a straight cut.
        let window = if tonal { window.without_tip() } else { window };
        let rings: Vec<Vec<[f64; 2]>> = polygons
            .into_iter()
            .map(|ring| {
                ring.into_iter()
                    .map(|p| [f64::from(p.x), f64::from(p.y)])
                    .collect()
            })
            .collect();
        let clipped = window.clip(&rings).map_err(anyhow::Error::msg)?;
        polygons = Vec::with_capacity(clipped.len());
        // Clipping can introduce a long edge between two bristles.
        // Sample it at the same spacing as the original bent outline.
        let stride = f64::from(stride);
        for ring in clipped {
            let mut polygon = Vec::new();
            for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                let dx = (b[0] - a[0]).abs();
                let steps = if dx > 1.01 * stride {
                    (dx / stride).ceil()
                } else {
                    1.
                };
                budget.spend(steps, 0.)?;
                for i in 0..steps as usize {
                    let t = i as f64 / steps;
                    let [x, y] = std::array::from_fn(|j| (a[j] + t * (b[j] - a[j])) as f32);
                    polygon.push(Point::new(x, y));
                }
            }
            polygons.push(polygon);
        }
    }
    let place = |at: Point, tangent: Point, offset: f32| {
        Point::new(at.x - tangent.y * offset, at.y + tangent.x * offset)
    };
    let knots = fit.knots();
    let artwork_knots: Vec<f32> = knots.iter().map(|&knot| fit.x(knot)).collect();
    // The distances along each run where a column of tonal artwork stands.
    let mut stations = Vec::new();
    // The path of a column point as the column turns about a corner, from
    // one share of the turn to another.
    let steps = |corner: &Corner, offset: f32| {
        ((corner.turn.abs() / (8. * CHORD / offset.abs()).sqrt()).ceil() as usize).max(1)
    };
    let sweep = |corner: &Corner, offset: f32, from: f32, to: f32| -> Vec<Point> {
        if offset == 0. {
            return vec![corner.vertex];
        }
        let steps = steps(corner, offset);
        let normal = Point::new(-corner.before.y, corner.before.x);
        (0..=steps)
            .map(|step| {
                let share = from + (to - from) * step as f32 / steps as f32;
                let (sin, cos) = (corner.turn * share).sin_cos();
                Point::new(
                    corner.vertex.x + offset * (normal.x * cos - normal.y * sin),
                    corner.vertex.y + offset * (normal.x * sin + normal.y * cos),
                )
            })
            .collect()
    };

    // Between corners the fit is smooth. Cut the artwork into one slab per
    // smooth run so that no outline edge bridges a corner.
    let mut cuts = vec![0.];
    cuts.extend(corners.iter().map(|corner| corner.at));
    cuts.push(length);
    let mut boundaries: Vec<_> = cuts.iter().map(|at| fit.x(*at)).collect();
    // If the protected ends meet exactly on a turn, give the collapsed
    // middle its own slab. The next run starts at the far side of it.
    let ([_, tail], [near, far]) = fit.middle;
    let collapsed = corners
        .iter()
        .position(|corner| near == far && near == corner.at);
    if let Some(index) = collapsed {
        boundaries.insert(index + 2, tail);
    }
    // Rounding at a protected end must not reverse adjacent cuts.
    for i in 1..boundaries.len() {
        boundaries[i] = boundaries[i].max(boundaries[i - 1]);
    }
    let slabs = cut_runs(polygons, &boundaries, budget)?;
    if let Some(index) = collapsed.filter(|&i| corners[i].sweep) {
        let corner = &corners[index];
        let middle = index + 1;
        let spans = projected_ink(&slabs[middle], boundaries[middle], boundaries[middle + 1]);
        for [a, b] in spans {
            let (a, b) = (fit.offset(corner.at, a), fit.offset(corner.at, b));
            // Each side of the centerline sweeps a separate positive sector.
            for (from, to) in [(a, b.min(0.)), (a.max(0.), b)] {
                if from >= to {
                    continue;
                }
                budget.spend(
                    2. + steps(corner, from) as f64 + steps(corner, to) as f64,
                    0.,
                )?;
                let mut sector = sweep(corner, from, 0., 1.);
                sector.extend(sweep(corner, to, 1., 0.));
                if (from + to) * corner.turn > 0. {
                    sector.reverse();
                }
                out.add_polygon(&sector, true);
            }
        }
    }
    for (run, ends) in cuts.windows(2).enumerate() {
        let entering = run.checked_sub(1).map(|index| &corners[index]);
        let leaving = corners.get(run);
        let slab = run + usize::from(collapsed.is_some_and(|index| run > index));
        let (low, high) = (boundaries[slab], boundaries[slab + 1]);
        let lay = |out: &mut PathBuilder,
                   points: &[Point],
                   reverse: bool,
                   budget: &mut Budget|
         -> Result<()> {
            if points.len() < 3 {
                return Ok(());
            }
            let mut mapped = Vec::with_capacity(points.len());
            // A vertical edge lays many offsets on the same contour frame.
            let mut previous = None;
            for (index, point) in points.iter().enumerate() {
                // The corner whose column this vertex lies on, and the
                // shares of its turn at this run's side and at the other.
                // A cut just shy of the column in artwork coordinates can
                // land exactly on it in path distance. Keep this run's tangent.
                let distance = fit.distance(point.x).clamp(0., length);
                let (corner, home, away) = match (entering, leaving) {
                    (Some(corner), _)
                        if point.x <= low || (!corner.sweep && distance <= corner.at) =>
                    {
                        (corner, 1., 0.)
                    }
                    (_, Some(corner))
                        if point.x >= high || (!corner.sweep && distance >= corner.at) =>
                    {
                        (corner, 0., 1.)
                    }
                    _ => {
                        let frame = match previous {
                            Some((d, frame)) if d == distance.to_bits() => frame,
                            _ => {
                                let frame = contour.pos_tan(distance);
                                previous = Some((distance.to_bits(), frame));
                                frame
                            }
                        };
                        if let Some((at, tangent)) = frame {
                            mapped.push(place(at, tangent, fit.offset(distance, point.y)));
                        }
                        continue;
                    }
                };
                let facing = if home == 0. {
                    corner.before
                } else {
                    corner.after
                };
                if !corner.sweep {
                    // A width step on a cut has only the selected side.
                    let [before, after] = fit.tone_samples(corner.at);
                    let width = if home == 0. { before } else { after }.width;
                    let offset = (point.y / fit.size[1] - 0.5) * width;
                    mapped.push(place(corner.vertex, facing, offset));
                    continue;
                }
                mapped.push(place(corner.vertex, facing, fit.offset(corner.at, point.y)));
                let next = points[(index + 1) % points.len()];
                if (home == 0. && next.x < high) || (home == 1. && next.x > low) {
                    continue;
                }
                // An edge along the column. The column turns about the
                // vertex, and each side of the center line sweeps a sector.
                let (first, last) = (
                    fit.offset(corner.at, point.y),
                    fit.offset(corner.at, next.y),
                );
                let halves = if first * last < 0. {
                    vec![(first, 0.), (0., last)]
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
                    budget.spend(
                        2. + steps(corner, from) as f64 + steps(corner, to) as f64,
                        0.,
                    )?;
                    let mut sector = sweep(corner, from, home, away);
                    sector.extend(sweep(corner, to, away, home));
                    // The sweep runs forward on the outside of the turn and
                    // backward on the inside. A sector that runs the way
                    // its part does joins the part, so that the next run's
                    // part overlaps it. The others stand alone.
                    let outside = (from + to) * corner.turn < 0.;
                    if outside != reverse {
                        mapped.extend_from_slice(&sector[1..sector.len() - 1]);
                    } else {
                        if !outside {
                            sector.reverse();
                        }
                        let sector = straighten(&sector);
                        if sector.len() >= 3 {
                            out.add_polygon(&sector, true);
                        }
                    }
                }
            }
            if reverse {
                mapped.reverse();
            }
            let mapped = straighten(&mapped);
            if mapped.len() >= 3 {
                out.add_polygon(&mapped, true);
            }
            Ok(())
        };

        let sections = sections(contour, ends[0], ends[1], fit.widest());
        if tonal {
            // Keep distances before mapping to artwork x. A collapsed slice
            // cannot be inverted. Never lay artwork on a hidden interval.
            let lo = ends[0].max(fit.visible[0]);
            let hi = ends[1].min(fit.visible[1]);
            let mut run = Vec::new();
            if hi > lo {
                run.reserve(sections.len() + 1);
                run.extend([lo, hi]);
                run.extend(
                    sections
                        .iter()
                        .map(|s| s.to)
                        .filter(|&at| at > lo && at < hi),
                );
                run.extend(knots.iter().copied().filter(|&at| at > lo && at < hi));
                run.sort_by(f32::total_cmp);
                run.dedup();
            }
            stations.push(run);
        }
        // A vertex at every seam keeps the fitted edges short where the run
        // bends, and one at every knot of the width keeps its corners.
        let mut seams: Vec<f32> = sections[1..]
            .iter()
            .map(|section| fit.x(section.from))
            .chain(
                artwork_knots
                    .iter()
                    .copied()
                    .filter(|knot| *knot > low && *knot < high),
            )
            .collect();
        seams.sort_by(f32::total_cmp);
        seams.dedup();
        let folds: Vec<Fold> = [1., -1.]
            .into_iter()
            .filter_map(|sign| Fold::new(&sections, fit, sign))
            .collect();
        for polygon in &slabs[slab] {
            let whole = split(polygon, &seams, budget)?;
            if whole.len() < 3 {
                continue;
            }
            // Beyond a fold the fit turns the artwork over. Reverse that
            // part so it adds to what it lands on.
            if folds.is_empty() {
                lay(out, &whole, false, budget)?;
                continue;
            }
            let mut body = whole.clone();
            for fold in &folds {
                let turned = fold.part(&whole, false, budget)?;
                lay(out, &turned, true, budget)?;
                body = fold.part(&body, true, budget)?;
            }
            lay(out, &body, false, budget)?;
        }
    }
    let piece = tonal.then(|| strips::piece(contour, fit, &corners, &stations));
    Ok(piece.filter(|piece| !(piece.runs.is_empty() && piece.turns.is_empty())))
}

#[cfg(test)]
mod tests {
    use super::super::{
        Artwork, Brush, Kind, Profile, coverage,
        fit::MEASURE,
        tests::{BOX, ENDS, artwork, brushed, covers, fitted, profiled, sampled},
    };
    use super::*;
    use skia_safe::ContourMeasureIter;

    #[test]
    fn progressive_reveal_keeps_gaps_and_delays_shorter_bristles() -> Result<()> {
        // Original CC0 strip with a paper gap and a shorter upper bristle.
        let art = Artwork::Ink(artwork(
            100.,
            20.,
            r#"<path fill-rule="evenodd" d="M0 0H90V10H100V20H0Z M35 2H45V18H35Z"/>"#,
        ));
        let route = Path::from_svg("M0 40H100").unwrap();
        let mut brush = Brush {
            art: &art,
            kind: Kind::Progressive,
            profile: None,
            ends: [0., 20.],
        };
        let at =
            |brush: &Brush<'_>, start, end| coverage(brush, &route, 20., 1., Some([start, end]));
        let first = at(&brush, 0., 0.05)?;
        assert!(!covers(&first, 3., 35.) && covers(&first, 3., 45.));
        let half = at(&brush, 0., 0.5)?;
        assert!(!covers(&half, 40., 45.));
        assert!(!covers(&half, 48., 35.) && covers(&half, 48., 45.));
        let later = at(&brush, 0.2, 0.7)?;
        assert!(!covers(&later, 10., 35.) && covers(&later, 48., 35.));
        assert!(!covers(&later, 40., 45.));
        assert_eq!(
            at(&brush, 0., 1.)?,
            coverage(&brush, &route, 20., 1., None)?
        );
        brush.ends = [0., 0.];
        let flat = at(&brush, 0., 0.5)?;
        assert!(covers(&flat, 48., 35.) && !covers(&flat, 52., 35.));
        Ok(())
    }

    #[test]
    fn progressive_keeps_the_full_profile_but_only_sweeps_interior_corners() -> Result<()> {
        let art = Artwork::Ink(artwork(100., 20., BOX));
        let brush = Brush {
            art: &art,
            kind: Kind::Progressive,
            profile: Some(Profile {
                stops: vec![[0., 0.5], [0.5, 2.], [1., 0.5]],
            }),
            ends: [0.; 2],
        };
        let route = Path::from_svg("M20 100H100V180").unwrap();
        let half = coverage(&brush, &route, 20., 1., Some([0., 0.5]))?;
        // The arriving strip has the full swell, but has not turned.
        assert!(covers(&half, 96., 85.) && !covers(&half, 110., 90.));
        assert!(!covers(&half, 60., 84.) && !covers(&half, 100., 125.));
        let rest = coverage(&brush, &route, 20., 1., Some([0.5, 1.]))?;
        assert!(covers(&rest, 115., 104.) && !covers(&rest, 110., 90.));
        let across = coverage(&brush, &route, 20., 1., Some([0.49, 0.51]))?;
        assert!(covers(&across, 110., 90.));
        Ok(())
    }

    #[test]
    fn progressive_decimal_cuts_end_on_the_selected_side_of_the_turn() -> Result<()> {
        let art = Artwork::Ink(artwork(100., 20., BOX));
        let brush = Brush {
            art: &art,
            kind: Kind::Progressive,
            profile: None,
            ends: [0.; 2],
        };
        for (d, at) in [
            ("M-65.8 0H0V74.2", 0.47),
            ("M-67.2 0H0V72.8", 0.48),
            ("M-67.9 0H0V72.1", 0.485),
        ] {
            let route = Path::from_svg(d).unwrap();
            let draw = |range| coverage(&brush, &route, 48., 1., Some(range));
            let before = draw([0., at])?;
            let after = draw([at, 1.])?;
            assert!(
                covers(&before, -1., -18.) && !covers(&before, 10., -10.),
                "{d}"
            );
            assert!(covers(&after, 18., 1.) && !covers(&after, 10., -10.), "{d}");
            assert!(covers(&draw([0., at + 0.001])?, 10., -10.), "{d}");
            assert!(covers(&draw([at - 0.001, 1.])?, 10., -10.), "{d}");
        }
        Ok(())
    }

    #[test]
    fn protected_ends_keep_their_proportions() {
        let art = artwork(100., 20., ENDS);
        // At width 40 one unit of artwork spans 2 across, so each end is 20
        // long, and the middle stretches 80 units of artwork over 260.
        let mark = brushed(&art, Kind::Stretch, "M20 40H320", 40., None, [10., 10.]);
        assert!(covers(&mark, 30., 58.) && covers(&mark, 30., 22.));
        assert!(covers(&mark, 45., 43.) && !covers(&mark, 45., 47.));
        assert!(covers(&mark, 310., 50.) && !covers(&mark, 310., 54.));
        // Without slices the head is 30 long.
        let plain = fitted(&art, Kind::Stretch, "M20 40H320", 40.);
        assert!(covers(&plain, 45., 58.));
        // An unprotected tail stretches with the middle.
        let head = brushed(&art, Kind::Stretch, "M20 40H320", 40., None, [10., 0.]);
        assert!(covers(&head, 295., 50.) && !covers(&mark, 295., 50.));
    }

    #[test]
    fn short_pieces_shrink_both_ends_alike() {
        let art = artwork(100., 20., ENDS);
        // The ends would take 40 of a piece 30 long, so each takes 15 and
        // nothing is left between them. Across, the scale is unchanged.
        let mark = brushed(&art, Kind::Stretch, "M20 40H50", 40., None, [10., 10.]);
        assert!(covers(&mark, 30., 58.) && covers(&mark, 34., 58.));
        assert!(covers(&mark, 40., 50.) && !covers(&mark, 40., 54.));
        assert!(!covers(&mark, 36., 58.));
    }

    #[test]
    fn a_profile_sets_the_width_along_the_piece() {
        let art = artwork(100., 20., BOX);
        // From nothing at the start to twice the width at the end.
        let mark = profiled(
            &art,
            Kind::Stretch,
            "M0 0H200",
            20.,
            Some(&[[0., 0.], [1., 2.]]),
        );
        // At x = 100 the width is 20, 10 to a side.
        assert!(covers(&mark, 100., 9.) && covers(&mark, 100., -9.));
        assert!(!covers(&mark, 100., 11.) && !covers(&mark, 100., -11.));
        // At x = 150 it is 30, and at x = 10 it is 2.
        assert!(covers(&mark, 150., 14.) && !covers(&mark, 150., 16.));
        assert!(covers(&mark, 10., 0.5) && !covers(&mark, 10., 1.5));
        // A knot in the middle of a run is kept as a corner of the mark.
        let peak = profiled(
            &art,
            Kind::Stretch,
            "M0 0H200",
            20.,
            Some(&[[0., 0.], [0.5, 2.], [1., 0.]]),
        );
        assert!(covers(&peak, 100., 19.5) && covers(&peak, 90., 17.5) && !covers(&peak, 90., 18.5));
    }

    #[test]
    fn a_profile_turns_with_the_column_at_a_corner() {
        let art = artwork(100., 20., BOX);
        // Width 12 at the ends, rising to 24 at the corner, 60 along.
        let mark = profiled(
            &art,
            Kind::Stretch,
            "M0 0H60V40",
            12.,
            Some(&[[0., 1.], [0.6, 2.], [1., 1.]]),
        );
        // The outside of the turn is a quarter disc of radius 12.
        assert!(covers(&mark, 68., -8.) && !covers(&mark, 69.5, -9.5));
        // At x = 10 the width has grown by a sixth, to 14.
        assert!(covers(&mark, 10., 6.5) && !covers(&mark, 10., 7.5));
    }

    #[test]
    fn a_full_box_paints_the_plain_band_with_butt_ends() {
        let art = artwork(100., 20., BOX);
        let mark = fitted(&art, Kind::Stretch, "M10 30H210", 12.);
        assert!(covers(&mark, 110., 35.5) && covers(&mark, 110., 24.5));
        assert!(!covers(&mark, 110., 36.5) && !covers(&mark, 110., 23.5));
        assert!(covers(&mark, 10.5, 30.) && covers(&mark, 209.5, 30.));
        assert!(!covers(&mark, 9.5, 30.) && !covers(&mark, 210.5, 30.));
    }

    #[test]
    fn the_whole_artwork_is_fitted_to_the_piece() {
        // A taper from the full height at its start to a point at its end.
        let art = artwork(100., 20., r#"<path d="M0 0L100 10L0 20Z"/>"#);
        let half = fitted(&art, Kind::Stretch, "M0 0H100", 20.);
        let whole = fitted(&art, Kind::Stretch, "M0 0H200", 20.);
        // Half way along either piece the taper is half as tall.
        assert!(covers(&half, 50., 4.5) && !covers(&half, 50., 5.5));
        assert!(covers(&whole, 100., 4.5) && !covers(&whole, 100., 5.5));
        // The same point changes as the piece grows.
        assert!(!covers(&half, 50., 7.) && covers(&whole, 50., 7.));
        assert!(covers(&half, 99., 0.) && !covers(&half, 101., 0.));
    }

    #[test]
    fn a_corner_turns_the_artwork_column_about_the_vertex() {
        let art = artwork(100., 20., BOX);
        let mark = fitted(&art, Kind::Stretch, "M0 0H60V40", 12.);
        // The outside of the turn is round, as a round join is.
        assert!(covers(&mark, 64., -4.) && !covers(&mark, 65.5, -5.5));
        assert!(covers(&mark, 57., 3.) && covers(&mark, 30., 5.5) && covers(&mark, 65.5, 20.));
        assert!(!covers(&mark, 30., 6.5) && !covers(&mark, 60., 40.5));

        // A rail along the inside edge keeps its distance from the vertex
        // through the turn.
        let rail = artwork(100., 20., r#"<path d="M0 18H100V20H0Z"/>"#);
        let mark = fitted(&rail, Kind::Stretch, "M0 0H60V40", 12.);
        assert!(covers(&mark, 30., 5.4) && covers(&mark, 54.6, 20.));
        assert!(covers(&mark, 56.18, 3.82));
        assert!(!covers(&mark, 58., 2.) && !covers(&mark, 64., -4.));
    }

    #[test]
    fn folded_artwork_adds_to_what_it_lands_on() {
        // A circle of radius 10 stroked 60 wide: the inner half of the
        // artwork crosses the center and lands on the far side.
        let art = artwork(100., 20., BOX);
        let mark = fitted(
            &art,
            Kind::Stretch,
            "M60 50A10 10 0 0 1 40 50A10 10 0 0 1 60 50Z",
            60.,
        );
        // The lap's two ends lie along y = 50 to the right of the center,
        // and a point on an edge has no side. Probe beside them.
        for (x, y) in [(50., 50.), (55., 55.), (50., 65.), (88., 51.), (50., 11.)] {
            assert!(covers(&mark, x, y), "({x}, {y})");
        }
        assert!(!covers(&mark, 91., 51.) && !covers(&mark, 50., 9.));
    }

    #[test]
    fn a_tight_hook_after_a_long_lead_is_read() {
        // A lead of 550 into a hook far tighter than half the width, with a
        // small kink in it. For one slab at the kink the normals meet on the
        // other side of the route. That fold begins and ends at once, and
        // this far along the artwork its ramps are shorter than the spacing
        // of the values that hold them.
        let art = artwork(100., 20., BOX);
        let mark = fitted(
            &art,
            Kind::Stretch,
            "M0 100H550C550.12 100 550.24 99.96 550.32 99.88C550.4 99.81 550.45 99.7 550.46 99.6",
            84.,
        );
        // The lead is the plain band.
        assert!(covers(&mark, 300., 59.) && !covers(&mark, 300., 57.));
        // The outside of the hook sweeps a quarter turn about its end, and
        // nothing lies beyond the last column.
        assert!(covers(&mark, 570., 120.) && !covers(&mark, 585., 135.));
        assert!(!covers(&mark, 575., 85.));
        // No ink strays from the band and the sweep. Sample the square of
        // 200 units that has the hook at its middle.
        let fill = |canvas: &skia_safe::Canvas| {
            let mut paint = skia_safe::Paint::default();
            paint.set_anti_alias(true);
            canvas.translate((-450., 0.));
            canvas.draw_path(&mark, &paint);
        };
        let ink = sampled(4, &fill);
        for y in 0..200usize {
            for x in 0..200usize {
                let outside = !(57..143).contains(&y) || x >= 144 || (x >= 102 && y <= 97);
                assert!(
                    !outside || ink[y * 200 + x] < 8.,
                    "({}, {y}): {}",
                    x + 450,
                    ink[y * 200 + x]
                );
            }
        }
        assert!(ink[100 * 200 + 90] >= 255. && ink[120 * 200 + 120] >= 255.);
    }

    #[test]
    fn a_full_box_paints_what_a_round_joined_stroke_paints() {
        let art = artwork(100., 20., BOX);
        for (data, width) in [
            ("M20.3 40.6L170.2 90.4", 30.),
            ("M40 60H160V180", 40.),
            ("M40.3 60.7L150.2 70.4L60.6 170.3", 30.),
            ("M40 100C80 20 120 180 160 100", 30.),
            ("M60 100C90 60 110 60 100 100S70 140 140 120", 60.),
            ("M20.3 60.7L100.2 70.4L170.6 120.3", 30.),
            ("M30 150L100 100L40 40", 30.),
            ("M50 50H150V150H50V50", 24.),
        ] {
            let contour = Path::from_svg(data).unwrap();
            let mark = fitted(&art, Kind::Stretch, data, width);
            let fill = |canvas: &skia_safe::Canvas| {
                let mut paint = skia_safe::Paint::default();
                paint.set_anti_alias(true);
                canvas.draw_path(&mark, &paint);
            };
            let stroke = |canvas: &skia_safe::Canvas| {
                let mut paint = skia_safe::Paint::default();
                paint.set_anti_alias(true);
                paint.set_style(skia_safe::paint::Style::Stroke);
                paint.set_stroke_width(width);
                paint.set_stroke_join(skia_safe::paint::Join::Round);
                canvas.draw_path(&contour, &paint);
            };
            let (brushed, plain) = (sampled(8, &fill), sampled(8, &stroke));
            for (index, (a, b)) in brushed.iter().zip(&plain).enumerate() {
                assert!(
                    (a - b).abs() <= 12.,
                    "{data} at ({}, {}): {a} against {b}",
                    index % 200,
                    index / 200
                );
            }
            // Away from its edge the mark is filled whole: its parts leave
            // no seam between them.
            let plainly = sampled(1, &fill);
            for y in 1..199usize {
                for x in 1..199usize {
                    let within = (y - 1..=y + 1)
                        .all(|y| (x - 1..=x + 1).all(|x| brushed[y * 200 + x] >= 255.));
                    assert!(
                        !within || plainly[y * 200 + x] >= 254.,
                        "{data} at ({x}, {y}): {}",
                        plainly[y * 200 + x]
                    );
                }
            }
        }
    }

    /// Whether a column as wide as the stroke passes through a point as it
    /// travels along a run and turns about its corners. A full box marks
    /// exactly the points it passes.
    fn swept(frames: &[(Point, Point)], width: f32, point: Point) -> bool {
        frames.windows(2).any(|pair| {
            let ahead = |(at, heading): (Point, Point)| (point - at).dot(heading);
            ahead(pair[0]) * ahead(pair[1]) <= 0. && (point - pair[0].0).length() <= width / 2.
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
            let mark = fitted(&art, Kind::Stretch, run, width);
            let path = Path::from_svg(run).unwrap();
            let contour = ContourMeasureIter::new(&path, false, Some(MEASURE))
                .next()
                .unwrap();
            let count = (contour.length() / 0.02).ceil() as usize;
            let frames: Vec<(Point, Point)> = (0..=count)
                .filter_map(|index| contour.pos_tan(contour.length() * index as f32 / count as f32))
                .collect();
            let mut compared = 0;
            for row in 0..50 {
                for column in 0..50 {
                    let point = Point::new(column as f32 * 4. + 0.37, row as f32 * 4. + 0.61);
                    let expected = swept(&frames, width, point);
                    // Skip a point too near the edge of the mark to call.
                    let settled = [(0.15, 0.), (-0.15, 0.), (0., 0.15), (0., -0.15)]
                        .into_iter()
                        .all(|(dx, dy)| {
                            swept(&frames, width, point + Point::new(dx, dy)) == expected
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
        let mark = fitted(&ring, Kind::Stretch, "M0 0H100", 20.);
        assert!(covers(&mark, 20., 0.) && covers(&mark, 50., 7.));
        assert!(!covers(&mark, 50., 0.) && !covers(&mark, 45., -4.));
    }
}
