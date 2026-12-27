//! How far the ink of a stretched brush goes. The edge of such a mark also runs
//! where no ink is: along a line on which a tight bend folds the artwork, and
//! along the cut of a reveal. And it follows the contour more finely in a larger
//! picture. Where the ink ends depends on none of that.
//!
//! A column of the artwork lands straight across the contour. So the farthest
//! ink is always on the edge of the artwork, or on the front of a reveal.
use super::{
    Brush,
    contour::{self, Corner, corners, sections},
    fit::{Fit, FitSpace, STEP, stretch_contours},
    polygons::polygons,
    progressive::Edge,
    strips::stations,
};
use anyhow::Result;
use nothing_picture::{
    Bounds, Contour, Place, Point, Route,
    vector::{away, cross, minus, right},
};

/// How many units of its fit a mark spans at least. A shape can be drawn in a box
/// of one unit and be scaled up, and its box has to be as good then.
const SPAN: f64 = 500.;

/// The corners of the smallest convex shape around all ink of a stretched mark.
/// They are the same at every size of the picture.
pub(in crate::render::ncf) fn hull(
    brush: &Brush<'_>,
    contours: &[Contour],
    width: f64,
    window: Option<[f64; 2]>,
) -> Result<Vec<Point>> {
    let art = brush.art.art();
    if width <= 0. || art.edges.is_empty() {
        return Ok(Vec::new());
    }
    let space = FitSpace::new(brush, contours, width, span(contours, width) / SPAN);
    let mut found = Vec::new();
    stretch_contours(brush, &space, window, |route, fit| {
        let polygons = polygons(&art.edges, STEP / fit.scale());
        let front = match fit.reveal {
            Some(window) if !brush.art.is_tone() => window.front(&polygons),
            _ => Ok(Vec::new()),
        };
        let edges = shown(&polygons, &front.map_err(anyhow::Error::msg)?);
        land(&mut found, &edges, &route, &fit);
        Ok(())
    })?;
    let corners = around(&found).into_iter();
    Ok(corners
        .map(|corner| corner.map(|at| at * space.unit))
        .collect())
}

/// How large a mark is on its longer side, more or less.
fn span(contours: &[Contour], width: f64) -> f64 {
    let mut bounds = Bounds::NOTHING;
    for curve in contours.iter().flat_map(|contour| &contour.curves) {
        let Place { across, down } = Place::HERE;
        let [x, y] = [across, down].map(|row| curve.reach(row));
        bounds.meet([x[0], y[0]]);
        bounds.meet([x[1], y[1]]);
    }
    let [across, down] = bounds.sides();
    across.max(down).max(0.) + width
}

/// A closed polygon in parts, each within one row of a front.
fn parts(polygon: &[Point], front: &[Edge]) -> Vec<(usize, [Point; 2])> {
    let mut parts = Vec::new();
    for (&a, &b) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        let edge = Edge::new(a, b);
        let mut first = front.partition_point(|end| end.b[1] <= edge.a[1]);
        let mut last = front.partition_point(|end| end.a[1] < edge.b[1]);
        if a[1] == b[1] {
            // The ink is to the right of its edge, so it is below one that goes to
            // the right.
            first = if a[0] < b[0] { first } else { last.max(1) - 1 };
            last = first + 1;
        }
        let part = |row: usize| {
            let part = [
                edge.a[1].max(front[row].a[1]),
                edge.b[1].min(front[row].b[1]),
            ];
            (row, part.map(|y| [edge.x(y), y]))
        };
        let rows = first..last.min(front.len());
        if a[1] == b[1] {
            parts.extend(rows.map(|row| (row, [a, b])));
        } else if a[1] < b[1] {
            parts.extend(rows.map(part));
        } else {
            let back = rows.rev().map(part);
            parts.extend(back.map(|(row, [top, bottom])| (row, [bottom, top])));
        }
    }
    parts
}

/// The edges of the ink that a reveal shows. If it ends in a front, that is one of
/// them wherever it meets ink.
fn shown(polygons: &[Vec<Point>], front: &[Edge]) -> Vec<[Point; 2]> {
    if front.is_empty() {
        let edges = polygons.iter().flat_map(|polygon| {
            let next = polygon.iter().cycle().skip(1);
            polygon.iter().zip(next).map(|(&a, &b)| [a, b])
        });
        return edges.collect();
    }
    let mut shown = Vec::new();
    // Where edges cross the front: in which part of it, how far along that, and
    // whether they go behind it.
    let mut met: Vec<(usize, f64, bool)> = Vec::new();
    let room = |[x, y]: Point, row: usize| front[row].x(y) - x;
    for polygon in polygons {
        let parts = parts(polygon, front);
        let mut last = parts.last().map_or(0, |(row, _)| *row);
        for (row, [a, b]) in parts {
            let [before, after] = [a, b].map(|at| room(at, row));
            if (room(a, last) < 0.) != (before < 0.) {
                // The front ends elsewhere in the next row.
                let upper = row.min(last);
                let [from, to] = [front[upper].b[0], front[upper + 1].a[0]];
                met.push((2 * upper + 1, (a[0] - from) / (to - from), before < 0.));
            }
            last = row;
            if (before < 0.) != (after < 0.) {
                let cut = away(a, minus(b, a), before / (before - after));
                let Edge { a: top, b: bottom } = front[row];
                met.push((
                    2 * row,
                    (cut[1] - top[1]) / (bottom[1] - top[1]),
                    after < 0.,
                ));
                shown.push(if before < 0. { [cut, b] } else { [a, cut] });
            } else if before >= 0. {
                shown.push([a, b]);
            }
        }
    }
    // From the top down, there is ink on the front from where an edge goes behind
    // it to where one comes back.
    let ends = front.iter().flat_map(|end| [end.a, end.b]);
    let line: Vec<[Point; 2]> = ends
        .clone()
        .zip(ends.skip(1))
        .map(|(a, b)| [a, b])
        .collect();
    met.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut depth = 0;
    for pair in met.windows(2) {
        let [(first, from, goes), (last, to, _)] = [pair[0], pair[1]];
        depth += if goes { 1 } else { -1 };
        if depth > 0 {
            let parts = (first..=last).zip(&line[first..]);
            shown.extend(parts.map(|(part, &[a, b])| {
                let ends = [
                    if part == first { from } else { 0. },
                    if part == last { to } else { 1. },
                ];
                ends.map(|share| away(a, minus(b, a), share))
            }));
        }
    }
    shown
}

/// Columns of the artwork that land on a part of the way which is as good as
/// straight.
struct Slab {
    columns: [f64; 2],
    /// How far along the way the first and the last one land, and how wide the
    /// mark is there.
    ways: [f64; 2],
    widths: [f64; 2],
    /// Where the way has corners before and after them.
    run: [f64; 2],
}

/// The slabs that show and that ink has room on.
fn slabs(route: &Route, fit: &Fit<'_>, corners: &[Corner]) -> Vec<Slab> {
    let knots = fit.knots();
    let mut cuts = vec![0.];
    cuts.extend(corners.iter().map(|corner| corner.at));
    cuts.push(fit.length);
    let mut slabs = Vec::new();
    for (index, run) in cuts.windows(2).enumerate() {
        let run = [run[0], run[1]];
        let entered = index.checked_sub(1).is_none_or(|at| corners[at].shown[1]);
        let left = corners.get(index).is_none_or(|corner| corner.shown[0]);
        if !(entered && left) {
            continue;
        }
        let sections = sections(route, run, fit.widest());
        for ways in stations(fit, run, &sections, &knots).windows(2) {
            let [_, first] = fit.tone_samples(ways[0]);
            let [last, _] = fit.tone_samples(ways[1]);
            if first.x < last.x && first.width.max(last.width) > 0. {
                slabs.push(Slab {
                    columns: [first.x, last.x],
                    ways: [ways[0], ways[1]],
                    widths: [first.width, last.width],
                    run,
                });
            }
        }
    }
    slabs
}

/// Where the edges of the ink land.
fn land(found: &mut Vec<Point>, edges: &[[Point; 2]], route: &Route, fit: &Fit<'_>) {
    let corners = corners(route, fit);
    let slabs = slabs(route, fit, &corners);
    // The columns that turn about each corner, and the rows of their ink. More than
    // one do where the ends of the artwork meet on it.
    let mut turns: Vec<(&Corner, [f64; 2], [f64; 2])> = corners
        .iter()
        .filter(|corner| corner.sweeps() && fit.width(corner.at) > 0.)
        .map(|corner| {
            let columns = fit.tone_samples(corner.at).map(|sample| sample.x);
            (corner, columns, [f64::INFINITY, f64::NEG_INFINITY])
        })
        .collect();
    // How far along the way the ink on each slab lies, and how far aside.
    let mut inks: Vec<Vec<Point>> = vec![Vec::new(); slabs.len()];
    let middle = fit.size[1] / 2.;
    for &[a, b] in edges {
        let [a, b] = if a[0] < b[0] { [a, b] } else { [b, a] };
        // An edge along a column ends where others go on.
        if a[0] == b[0] {
            continue;
        }
        let row = |x: f64| a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0]);
        let first = slabs.partition_point(|slab| slab.columns[1] <= a[0]);
        for (slab, ink) in slabs[first..].iter().zip(&mut inks[first..]) {
            let [first, last] = slab.columns;
            if first >= b[0] {
                break;
            }
            ink.extend([first.max(a[0]), last.min(b[0])].map(|x| {
                let share = (x - first) / (last - first);
                let [way, width] =
                    [slab.ways, slab.widths].map(|[from, to]| from + (to - from) * share);
                [way, (row(x) - middle) * width / fit.size[1]]
            }));
        }
        let first = turns.partition_point(|(_, columns, _)| columns[1] < a[0]);
        let met = turns[first..].iter_mut();
        for (_, columns, rows) in met.take_while(|(_, columns, _)| columns[0] <= b[0]) {
            for x in [columns[0].max(a[0]), columns[1].min(b[0])] {
                *rows = [rows[0].min(row(x)), rows[1].max(row(x))];
            }
        }
    }
    for (slab, ink) in slabs.iter().zip(inks) {
        // Finding the place of a point takes long, and few can be the farthest.
        found.extend(around(&ink).into_iter().map(|[way, aside]| {
            let frame = contour::frame(route, slab.run, way);
            away(frame.at, right(frame.way), aside)
        }));
    }
    for (corner, _, rows) in turns {
        if rows[0] < rows[1] {
            let ends = rows.map(|row| corner.sweep(fit.offset(corner.at, row), 0., 1.));
            found.extend(ends.into_iter().flatten());
        }
    }
}

/// The corners of the smallest convex shape around some points, clockwise.
fn around(points: &[Point]) -> Vec<Point> {
    let order = |a: &&Point, b: &&Point| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1]));
    let ends = [points.iter().min_by(order), points.iter().max_by(order)];
    let [Some(&first), Some(&last)] = ends else {
        return Vec::new();
    };
    let mut corners = vec![first];
    if first != last {
        turn(&mut corners, points, first, last);
        corners.push(last);
        turn(&mut corners, points, last, first);
    }
    corners
}

/// The corners between two others, on the left of the way from one to the other.
fn turn(corners: &mut Vec<Point>, points: &[Point], from: Point, to: Point) {
    let aside = |point: &Point| cross(minus(*point, from), minus(to, from));
    let left: Vec<Point> = points.iter().copied().filter(|at| aside(at) > 0.).collect();
    let farthest = left.iter().max_by(|a, b| aside(a).total_cmp(&aside(b)));
    if let Some(&farthest) = farthest {
        turn(corners, &left, from, farthest);
        corners.push(farthest);
        turn(corners, &left, farthest, to);
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        Artwork, Kind, Profile, coverage,
        tests::{BOX, artwork, contours},
    };
    use super::*;
    use nothing_picture::Outline;
    use std::path::Path;

    fn ink(size: [f32; 2], body: &str) -> Artwork {
        Artwork::Ink(artwork(size[0], size[1], body))
    }

    fn brush<'a>(art: &'a Artwork, ends: [f32; 2], stops: &[[f64; 2]]) -> Brush<'a> {
        Brush {
            art,
            kind: Kind::Progressive,
            profile: (!stops.is_empty()).then(|| Profile {
                stops: stops.to_vec(),
            }),
            ends,
        }
    }

    /// Left, top, right and bottom of a mark's ink.
    fn sides(brush: &Brush<'_>, route: &str, width: f64, window: Option<[f64; 2]>) -> [f64; 4] {
        let mut around = Bounds::NOTHING;
        for corner in hull(brush, &contours(route), width, window).unwrap() {
            around.meet(corner);
        }
        let Bounds { min, max } = around;
        [min[0], min[1], max[0], max[1]]
    }

    #[track_caller]
    fn near(is: [f64; 4], wanted: [f64; 4], far: f64) {
        let is_near = (0..4).all(|side| (is[side] - wanted[side]).abs() <= far);
        assert!(is_near, "{is:.4?}, not {wanted:?}");
    }

    #[test]
    fn a_mark_ends_with_its_ink() {
        let art = ink([100., 20.], r#"<path d="M20 5H80V10H20Z"/>"#);
        let plain = brush(&art, [0.; 2], &[]);
        near(
            sides(&plain, "M0 50H100", 20., None),
            [20., 45., 80., 50.],
            1e-6,
        );
        near(
            sides(&plain, "M50 0V100", 20., None),
            [50., 20., 55., 80.],
            1e-6,
        );
        // A corner turns the column that lands on it.
        let art = ink([100., 20.], BOX);
        let whole = brush(&art, [0.; 2], &[]);
        near(
            sides(&whole, "M0 50H50V100", 20., None),
            [0., 40., 60., 100.],
            0.02,
        );
    }

    #[test]
    fn a_mark_ends_with_its_ink_also_between_two_folds() {
        // Both small bends fold the artwork over to the left. Between them the way
        // goes around a large one, whose left side is the upper edge of the mark.
        let route =
            "M0 150H50A10 10 0 0 0 60 140V80A40 40 0 0 1 140 80V140A10 10 0 0 0 150 150H200";
        let art = ink([100., 20.], BOX);
        let whole = brush(&art, [0.; 2], &[]);
        near(sides(&whole, route, 40., None), [0., 20., 200., 170.], 0.02);
    }

    /// A shape can be drawn in a box of one unit and be scaled up.
    #[test]
    fn a_mark_ends_with_its_ink_however_small_it_is_drawn() {
        // Its end is round, and the way bends and has a corner.
        let art = ink([100., 20.], r#"<path d="M0 0H90A10 10 0 0 1 90 20H0Z"/>"#);
        let swells = brush(&art, [0., 20.], &[[0., 0.2], [0.4, 1.5], [1., 0.8]]);
        let route = contours("M20 100C60 0 140 200 180 100A40 40 0 1 1 110 60L90 140");
        let bounds = |by: f64, window| {
            let small = Place::scaled([by; 2]);
            let route: Vec<Contour> = route.iter().map(|way| way.placed(&small)).collect();
            let mut around = Bounds::NOTHING;
            for corner in hull(&swells, &route, 24. * by, window).unwrap() {
                around.meet(corner.map(|at| at / by));
            }
            [around.min, around.max]
        };
        for window in [None, Some([0., 0.3]), Some([0.2, 0.7]), Some([0.5, 1.])] {
            let large = bounds(10., window);
            for by in [1., 0.1, 1e-3] {
                let small = bounds(by, window);
                let off = (0..4).map(|at| (small[at / 2][at % 2] - large[at / 2][at % 2]).abs());
                let off = off.fold(0., f64::max);
                assert!(off < 0.02, "{window:?} at {by}: {small:?}, not {large:?}");
            }
        }
    }

    #[test]
    fn a_reveal_ends_with_the_ink_that_it_shows() {
        // A diamond, and two bristles that begin after 30 and after 60.
        let art = ink(
            [100.; 2],
            r#"<path d="M0 50L50 30L100 50L50 70ZM30 7H97V11H30ZM60 91L99 83V99Z"/>"#,
        );
        for (ends, window, wanted) in [
            ([0.; 2], [0., 0.1], [0., 46., 10., 54.]),
            ([0.; 2], [0., 0.25], [0., 40., 25., 60.]),
            ([0.; 2], [0., 0.4], [0., 7., 40., 66.]),
            ([0.; 2], [0.75, 0.86], [75., 7., 86., 96.333]),
            // The front follows the ink in the last 40, so each row trails by as
            // much as it falls short of the end there.
            ([0., 40.], [0., 0.1], [0., 48., 10., 52.]),
            ([0., 40.], [0., 0.35], [0., 7., 35., 57.]),
        ] {
            let shown = sides(&brush(&art, ends, &[]), "M0 50H100", 100., Some(window));
            near(shown, wanted, 1e-3);
        }
    }

    #[test]
    fn a_reveal_that_ends_on_a_corner_stays_on_its_side() {
        let art = ink([100., 20.], BOX);
        let swells = brush(&art, [0.; 2], &[[0., 0.5], [0.5, 2.], [1., 0.5]]);
        let route = "M20 100H100V180";
        let first = sides(&swells, route, 20., Some([0., 0.5]));
        near(first, [20., 80., 100., 120.], 1e-6);
        let last = sides(&swells, route, 20., Some([0.5, 1.]));
        near(last, [80., 100., 120., 180.], 1e-6);
        // Both lengths round, and the sum of them is not quite the corner.
        let even = brush(&art, [0.; 2], &[]);
        let first = sides(&even, "M-65.8 0H0V74.2", 20., Some([0., 0.47]));
        near(first, [-65.8, -10., 0., 10.], 1e-3);
    }

    #[test]
    fn nothing_that_is_squeezed_to_a_line_counts() {
        let art = ink([100., 20.], BOX);
        let ends_early = brush(&art, [0.; 2], &[[0., 1.], [0.3, 0.], [1., 0.]]);
        near(
            sides(&ends_early, "M0 50H50V100", 20., None),
            [0., 40., 30., 60.],
            1e-6,
        );
        let art = ink([100., 20.], BOX);
        let fades = brush(&art, [0.; 2], &[[0., 1.], [0.5, 0.], [1., 0.]]);
        near(
            sides(&fades, "M0 50H100", 20., None),
            [0., 40., 50., 60.],
            1e-6,
        );
        // Only the two ends have room, and what is tall is in the middle.
        let art = ink(
            [100., 20.],
            r#"<path d="M0 8H10V12H0ZM40 0H60V20H40ZM90 8H100V12H90Z"/>"#,
        );
        let short = brush(&art, [10.; 2], &[]);
        near(
            sides(&short, "M0 50H10", 20., None),
            [0., 48., 10., 52.],
            1e-6,
        );
        // Where they meet on a corner, the middle turns about it.
        near(
            sides(&short, "M0 50H5V55", 20., None),
            [-5., 40., 15., 60.],
            0.02,
        );
    }

    /// How much ink an outline has across, in bands from one side to the other.
    /// Each begins and ends so far along the axis, or against it.
    fn bands(outline: &Outline, axis: usize, sign: f64) -> Vec<([f64; 2], f64)> {
        let mut lines = Vec::new();
        for contour in outline.contours() {
            // Where each line begins and ends: how deep, and how far across.
            let turned = |at: Point| [at[axis] * sign, at[1 - axis]];
            let curves = contour.curves.iter();
            lines.extend(curves.map(|curve| [curve.start(), curve.end()].map(turned)));
        }
        lines.retain(|[a, b]| a[0] != b[0]);
        let top = |[a, b]: &[Point; 2]| a[0].min(b[0]);
        lines.sort_by(|a, b| top(a).total_cmp(&top(b)));
        let mut depths: Vec<f64> = lines.iter().flatten().map(|at| at[0]).collect();
        depths.sort_by(f64::total_cmp);
        depths.dedup();
        let mut lines = lines.into_iter().peekable();
        let mut crossed: Vec<[Point; 2]> = Vec::new();
        let much = |depth: &[f64]| {
            crossed.retain(|[a, b]| a[0].max(b[0]) > depth[0]);
            while let Some(line) = lines.next_if(|line| top(line) <= depth[0]) {
                crossed.push(line);
            }
            let middle = f64::midpoint(depth[0], depth[1]);
            let mut across: Vec<(f64, i32)> = crossed
                .iter()
                .map(|[a, b]| {
                    let at = a[1] + (b[1] - a[1]) * (middle - a[0]) / (b[0] - a[0]);
                    (at, if a[0] < b[0] { 1 } else { -1 })
                })
                .collect();
            across.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut around = 0;
            let ink = across.windows(2).map(|pair| {
                around += pair[0].1;
                f64::from(u8::from(around != 0)) * (pair[1].0 - pair[0].0)
            });
            ([depth[0], depth[1]], ink.sum())
        };
        depths.windows(2).map(much).collect()
    }

    #[test]
    fn a_painted_mark_ends_where_its_hull_does() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/brush-strokes/assets");
        for name in ["box", "bristles", "rail", "taper", "tip", "window"] {
            let art = Artwork::open(&folder.join(name).with_extension("svg")).unwrap();
            for route in [
                "M20 100H180",
                "M20 100C60 0 140 200 180 100",
                "M20 140H140V30",
                "M20 150H80A8 8 0 0 0 88 142V60A8 8 0 0 1 96 52H180",
                "M100 40A60 60 0 1 1 99.9 40Z",
            ] {
                for (stops, ends, window) in [
                    (&[][..], [0.; 2], None),
                    (&[[0., 0.2], [0.4, 1.5], [1., 0.]][..], [0.; 2], None),
                    (&[][..], [0.1, 0.3], Some([0., 0.35])),
                    (&[][..], [0., 0.2], Some([0.2, 0.7])),
                    (&[][..], [0.; 2], Some([0.4, 0.55])),
                ] {
                    let ends = ends.map(|share: f32| share * art.size()[0]);
                    let brush = brush(&art, ends, stops);
                    let mark = coverage(&brush, &contours(route), 24., 1., window).unwrap();
                    let sides = sides(&brush, route, 24., window);
                    for (side, end) in sides.into_iter().enumerate() {
                        let sign = if side < 2 { 1. } else { -1. };
                        let bands = bands(&mark, side % 2, sign);
                        // It ends at ink, however thin that is there. What is painted
                        // beyond are hairs: lines that should fall on each other.
                        let first = bands.iter().find(|(_, much)| *much > 1e-4);
                        let first = first.map_or(f64::INFINITY, |([from, _], _)| *from);
                        let beyond = |([from, to], much): &([f64; 2], f64)| {
                            (to.min(end * sign) - from).max(0.) * much
                        };
                        let beyond: f64 = bands.iter().map(beyond).sum();
                        assert!(
                            first <= end * sign + 0.02 && beyond < 0.5,
                            "{name} on {route}, {stops:?} {ends:?} {window:?}, side {side}: \
                             {end}, painted from {first} and {beyond} beyond"
                        );
                    }
                }
            }
        }
    }
}
