//! One copy of the artwork, bent along a contour.
use super::{
    artwork::Art,
    contour::{self, Corner, corners, sections},
    fit::{CHORD, Fit, STEP},
    fold::Fold,
    polygons::{Budget, cut_runs, polygon_points, polygons, split, straighten},
    progressive::Window,
    strips,
};
use anyhow::Result;
use nothing_picture::{
    Piece, Point, Route,
    vector::{away, minus, right},
};

/// Project the edges inside a collapsed slab onto the artwork's y axis.
/// The runs on either side already sweep their end columns, including
/// ink spanning the slab. Any additional ink must meet an outline edge
/// strictly inside it. Ignore the cuts themselves since they can connect
/// disjoint parts of a clipped polygon.
fn projected_ink(slab: &[Vec<Point>], low: f64, high: f64) -> Vec<[f64; 2]> {
    let mut spans = Vec::new();
    for polygon in slab {
        for (index, a) in polygon.iter().enumerate() {
            let b = polygon[(index + 1) % polygon.len()];
            if a[1] != b[1] && a[0].max(b[0]) > low && a[0].min(b[0]) < high {
                spans.push([a[1].min(b[1]), a[1].max(b[1])]);
            }
        }
    }
    spans.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]));
    let mut merged: Vec<[f64; 2]> = Vec::new();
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

/// The part of the artwork that a reveal has reached.
fn revealed(
    polygons: &[Vec<Point>],
    window: Window,
    stride: f64,
    budget: &mut Budget,
) -> Result<Vec<Vec<Point>>> {
    let clipped = window.clip(polygons).map_err(anyhow::Error::msg)?;
    let mut polygons = Vec::with_capacity(clipped.len());
    // Clipping can introduce a long edge between two bristles.
    // Sample it at the same spacing as the original bent outline.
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
                polygon.push(away(a, minus(b, a), i as f64 / steps));
            }
        }
        polygons.push(polygon);
    }
    Ok(polygons)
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
    draw: &mut impl FnMut(&[Point]),
    art: &Art,
    route: &Route,
    fit: &Fit<'_>,
    budget: &mut Budget,
    tonal: bool,
) -> Result<Option<Piece>> {
    let length = fit.length;
    let stride = STEP / fit.scale();
    let corners = corners(route, fit);
    // Each run keeps a section for each STEP of its length.
    let points = polygon_points(&art.edges, stride);
    let runs = corners.len() as f64 + 1.;
    budget.spend(points + length / STEP + runs, 0.)?;
    let mut polygons = polygons(&art.edges, stride);
    if let Some(window) = fit.reveal {
        // Resolve the cut in artwork space. A later pass at a crossing
        // cannot fill the empty channels in an earlier one. Tone limits
        // are applied to the texture, so its footprint uses a straight cut.
        let window = if tonal { window.without_tip() } else { window };
        polygons = revealed(&polygons, window, stride, budget)?;
    }
    let place = |at: Point, way: Point, offset: f64| away(at, right(way), offset);
    let knots = fit.knots();
    let artwork_knots: Vec<f64> = knots.iter().map(|&knot| fit.x(knot)).collect();
    // The distances along each run where a column of tonal artwork stands.
    let mut stations = Vec::new();
    // The path of a column point as the column turns about a corner, from
    // one share of the turn to another.
    let steps = |corner: &Corner, offset: f64| {
        ((corner.turn.abs() / (8. * CHORD / offset.abs()).sqrt()).ceil() as usize).max(1)
    };
    let sweep = |corner: &Corner, offset: f64, from: f64, to: f64| -> Vec<Point> {
        if offset == 0. {
            return vec![corner.vertex];
        }
        let steps = steps(corner, offset);
        let [x, y] = right(corner.before);
        (0..=steps)
            .map(|step| {
                let share = from + (to - from) * step as f64 / steps as f64;
                let (sin, cos) = (corner.turn * share).sin_cos();
                away(
                    corner.vertex,
                    [x * cos - y * sin, x * sin + y * cos],
                    offset,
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
                draw(&sector);
            }
        }
    }
    for (run, ends) in cuts.windows(2).enumerate() {
        let entering = run.checked_sub(1).map(|index| &corners[index]);
        let leaving = corners.get(run);
        let slab = run + usize::from(collapsed.is_some_and(|index| run > index));
        let (low, high) = (boundaries[slab], boundaries[slab + 1]);
        let mut lay = |points: &[Point], reverse: bool, budget: &mut Budget| -> Result<()> {
            if points.len() < 3 {
                return Ok(());
            }
            let mut mapped = Vec::with_capacity(points.len());
            // A vertical edge lays many offsets on the same contour frame.
            let mut previous = None;
            for (index, &[x, y]) in points.iter().enumerate() {
                // The corner whose column this vertex lies on, and the
                // shares of its turn at this run's side and at the other.
                // A cut just shy of the column in artwork coordinates can
                // land exactly on it in path distance. Keep this run's tangent.
                let distance = fit.distance(x).clamp(0., length);
                let (corner, home, away) = match (entering, leaving) {
                    (Some(corner), _) if x <= low || (!corner.sweep && distance <= corner.at) => {
                        (corner, 1., 0.)
                    }
                    (_, Some(corner)) if x >= high || (!corner.sweep && distance >= corner.at) => {
                        (corner, 0., 1.)
                    }
                    _ => {
                        let frame = match previous {
                            Some((d, frame)) if d == distance => frame,
                            _ => contour::frame(route, [ends[0], ends[1]], distance),
                        };
                        previous = Some((distance, frame));
                        mapped.push(place(frame.at, frame.way, fit.offset(distance, y)));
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
                    let offset = (y / fit.size[1] - 0.5) * width;
                    mapped.push(place(corner.vertex, facing, offset));
                    continue;
                }
                mapped.push(place(corner.vertex, facing, fit.offset(corner.at, y)));
                let next = points[(index + 1) % points.len()];
                if (home == 0. && next[0] < high) || (home == 1. && next[0] > low) {
                    continue;
                }
                // An edge along the column. The column turns about the
                // vertex, and each side of the center line sweeps a sector.
                let (first, last) = (fit.offset(corner.at, y), fit.offset(corner.at, next[1]));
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
                            draw(&sector);
                        }
                    }
                }
            }
            if reverse {
                mapped.reverse();
            }
            let mapped = straighten(&mapped);
            if mapped.len() >= 3 {
                draw(&mapped);
            }
            Ok(())
        };

        let sections = sections(route, [ends[0], ends[1]], fit.widest());
        if tonal {
            stations.push(strips::stations(fit, [ends[0], ends[1]], &sections, &knots));
        }
        // A vertex at every seam keeps the fitted edges short where the run
        // bends, and one at every knot of the width keeps its corners.
        let mut seams: Vec<f64> = sections[1..]
            .iter()
            .map(|section| fit.x(section.from))
            .chain(
                artwork_knots
                    .iter()
                    .copied()
                    .filter(|knot| *knot > low && *knot < high),
            )
            .collect();
        seams.sort_by(f64::total_cmp);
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
                lay(&whole, false, budget)?;
                continue;
            }
            let mut body = whole.clone();
            for fold in &folds {
                let turned = fold.part(&whole, false, budget)?;
                lay(&turned, true, budget)?;
                body = fold.part(&body, true, budget)?;
            }
            lay(&body, false, budget)?;
        }
    }
    let piece = tonal.then(|| strips::piece(route, fit, &corners, &stations));
    Ok(piece.filter(|piece| !(piece.runs.is_empty() && piece.turns.is_empty())))
}

#[cfg(test)]
mod tests {
    use super::super::{
        Artwork, Brush, Kind, Profile, coverage,
        tests::{BOX, ENDS, artwork, brushed, contours, covers, fitted, profiled, sampled},
    };
    use super::*;
    use nothing_picture::{Cap, Heading, Join, Outline, Place, Stroke, vector};

    #[test]
    fn progressive_reveal_keeps_gaps_and_delays_shorter_bristles() -> Result<()> {
        // Original CC0 strip with a paper gap and a shorter upper bristle.
        let art = Artwork::Ink(artwork(
            100.,
            20.,
            r#"<path fill-rule="evenodd" d="M0 0H90V10H100V20H0Z M35 2H45V18H35Z"/>"#,
        ));
        let route = contours("M0 40H100");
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
        let route = contours("M20 100H100V180");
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
            let route = contours(d);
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
            let stroke = Stroke {
                width,
                cap: Cap::Butt,
                join: Join::Round,
                limit: 4.,
            };
            let stroke = Outline::Trace(stroke.along(&contours(data)));
            let plain = sampled(stroke, Place::HERE);
            let brushed = sampled(fitted(&art, Kind::Stretch, data, width), Place::HERE);
            for (index, (a, b)) in brushed.iter().zip(&plain).enumerate() {
                let at = [index % 200, index / 200];
                assert!((a - b).abs() <= 12., "{data} at {at:?}: {a} against {b}");
            }
            // Away from its edge the mark is filled whole: its parts leave
            // no seam between them.
            for y in 1..199usize {
                for x in 1..199usize {
                    let within = (y - 1..=y + 1)
                        .all(|y| (x - 1..=x + 1).all(|x| plain[y * 200 + x] >= 255.));
                    let ink = brushed[y * 200 + x];
                    assert!(!within || ink >= 254., "{data} at ({x}, {y}): {ink}");
                }
            }
        }
    }

    /// Whether a column as wide as the stroke passes through a point as it
    /// travels along a run and turns about its corners. A full box marks
    /// exactly the points it passes.
    fn swept(frames: &[Heading], width: f64, point: Point) -> bool {
        frames.windows(2).any(|pair| {
            let ahead = |frame: Heading| vector::dot(minus(point, frame.at), frame.way);
            let far = vector::length(minus(point, pair[0].at));
            ahead(pair[0]) * ahead(pair[1]) <= 0. && far <= width / 2.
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
            let route = Route::along(&contours(run)[0]).unwrap();
            let count = (route.length() / 0.02).ceil() as usize;
            let frames: Vec<Heading> = (0..=count)
                .map(|index| route.at(route.length() * index as f64 / count as f64))
                .collect();
            let mut compared = 0;
            for row in 0..50 {
                for column in 0..50 {
                    let point = [f64::from(column) * 4. + 0.37, f64::from(row) * 4. + 0.61];
                    let expected = swept(&frames, width, point);
                    if mark.holds(point) == expected {
                        compared += 1;
                        continue;
                    }
                    // Only a point too near the edge of the mark to call may
                    // differ.
                    let settled = [[0.15, 0.], [-0.15, 0.], [0., 0.15], [0., -0.15]]
                        .into_iter()
                        .all(|off| swept(&frames, width, away(point, off, 1.)) == expected);
                    assert!(!settled, "{run} at {point:?}");
                }
            }
            assert!(compared > 2400, "{run}: {compared}");
        }
    }

    #[test]
    fn a_straight_side_stays_one_line_in_the_finest_units() -> Result<()> {
        // A box in groups that make it 400 times as large. Its sides take a
        // quarter of a million steps. Only its three corners turn, in some 300
        // steps on each side of the line and for each of the two that meet.
        let art = Artwork::Ink(artwork(100., 20., BOX));
        let brush = Brush {
            art: &art,
            kind: Kind::Stretch,
            profile: None,
            ends: [0.; 2],
        };
        let route = contours("M47.1 -7.5H159.89V42.5H47.1Z");
        let mark = coverage(&brush, &route, 13.2, 1. / 400., None)?;
        let contours = mark.contours();
        let curves: usize = contours.iter().map(|part| part.curves.len()).sum();
        assert!((1..4000).contains(&curves), "{curves}");
        assert!(covers(&mark, 100., -14.) && !covers(&mark, 100., -14.2));
        assert!(!covers(&mark, 100., 10.) && covers(&mark, 165., 20.));
        Ok(())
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
