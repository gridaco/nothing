//! Closed polygons: read from the edge of an artwork, cut and thinned. And how
//! much of that one stroke may ask for.
use super::fit::CHORD;
use anyhow::{Result, ensure};
use nothing_picture::{
    Point, Route,
    vector::{away, dot, minus},
};

/// Most points one brushed stroke may build: fitted outline points,
/// sections, the points of every scattered copy and the corners of the
/// triangles that lay tonal artwork.
pub(super) const POINTS: f64 = 16_777_216.;
/// Most edge/run intersections one brushed stroke may visit.
const CLIPS: f64 = 4_294_967_296.;

/// The points and clips one brushed stroke has spent, against `POINTS` and
/// `CLIPS`.
#[derive(Clone, Copy, Default)]
pub(super) struct Budget {
    pub(super) points: f64,
    pub(super) clips: f64,
}

impl Budget {
    pub(super) fn spend(&mut self, points: f64, clips: f64) -> Result<()> {
        self.points += points;
        self.clips += clips;
        // A count that is not a number passes neither test.
        ensure!(
            self.points <= POINTS && self.clips <= CLIPS,
            "a brushed stroke needs too many points"
        );
        Ok(())
    }
}

/// Into how many parts a curve is cut so that none is longer than `stride`.
fn parts(length: f64, stride: f64) -> f64 {
    (length / stride).ceil().max(1.)
}

/// How many points `polygons` makes, counted without making them.
pub(super) fn polygon_points(edges: &[Route], stride: f64) -> f64 {
    let curves = edges.iter().flat_map(Route::curves);
    curves.map(|(_, [from, to])| parts(to - from, stride)).sum()
}

/// A polygon for each contour, with no edge longer than `stride`. Every point
/// between two curves is kept, so sharp tips survive.
pub(super) fn polygons(edges: &[Route], stride: f64) -> Vec<Vec<Point>> {
    let polygon = |edge: &Route| {
        let mut points = Vec::new();
        for (curve, [from, to]) in edge.curves() {
            let count = parts(to - from, stride);
            for part in 0..count as usize {
                let share = part as f64 / count;
                points.push(if curve.is_line() || part == 0 {
                    curve.at(share)
                } else {
                    edge.at(from + (to - from) * share).at
                });
            }
        }
        points
    };
    edges.iter().map(polygon).collect()
}

/// Where an edge crosses a line of constant x.
fn crossing(a: Point, b: Point, x: f64) -> Point {
    [x, a[1] + (b[1] - a[1]) * ((x - a[0]) / (b[0] - a[0]))]
}

/// Visit each directed edge once, sending it only to the runs it meets.
/// Entries and exits lie exactly on the cut, so connecting them in the
/// winding order of the source polygon closes each clipped polygon. A
/// point on a cut belongs to both neighbors, including a vertical edge.
pub(super) fn cut_runs(
    polygons: Vec<Vec<Point>>,
    cuts: &[f64],
    budget: &mut Budget,
) -> Result<Vec<Vec<Vec<Point>>>> {
    let count = cuts.len() - 1;
    if count == 1
        && polygons
            .iter()
            .flatten()
            .all(|p| p[0] >= cuts[0] && p[0] <= cuts[1])
    {
        return Ok(vec![polygons]);
    }
    let mut slabs = vec![Vec::new(); count];
    let mut owner = vec![None; count];
    for (id, polygon) in polygons.into_iter().enumerate() {
        let mut touched = Vec::new();
        let (mut left, mut right) = (f64::INFINITY, f64::NEG_INFINITY);
        for (index, &a) in polygon.iter().enumerate() {
            let b = polygon[(index + 1) % polygon.len()];
            left = left.min(a[0]);
            right = right.max(a[0]);
            let first = cuts[1..].partition_point(|x| *x < a[0].min(b[0]));
            let end = cuts[..count].partition_point(|x| *x <= a[0].max(b[0]));
            if first >= end {
                continue;
            }
            budget.spend(0., (end - first) as f64)?;
            for run in first..end {
                let (low, high) = (cuts[run], cuts[run + 1]);
                let slab = &mut slabs[run];
                if owner[run] != Some(id) {
                    slab.push(Vec::new());
                    owner[run] = Some(id);
                    touched.push(run);
                }
                let part = slab.last_mut().unwrap();
                // Cut the low end first, including when the edge spans
                // both cuts. Keep the same rounding as successive clips.
                let start = if a[0] < low { crossing(a, b, low) } else { a };
                let finish = if b[0] < low { crossing(a, b, low) } else { b };
                if a[0] < low {
                    budget.spend(1., 0.)?;
                    part.push(start);
                }
                if a[0] > high || b[0] > high {
                    budget.spend(1., 0.)?;
                    part.push(crossing(start, finish, high));
                }
                if b[0] <= high {
                    // A vertex right on a cut already belongs to the
                    // preceding run. Charge each extra copy, including
                    // when several cuts round to the same coordinate.
                    if b[0] < low || (run > 0 && b[0] == low) {
                        budget.spend(1., 0.)?;
                    }
                    part.push(finish);
                }
            }
        }
        // Straightening opens a polygon at its first vertex. Preserve
        // that choice: each clipping pass which changes the polygon starts
        // with the first edge's output rather than its starting vertex.
        for run in touched {
            let part = slabs[run].last_mut().unwrap();
            let (low, high) = (cuts[run], cuts[run + 1]);
            match (left < low, right > high) {
                (false, false) => part.rotate_right(1),
                (true, true) => {
                    let first = if polygon[0][0] < low {
                        // The first point surviving the low cut is an entry.
                        1
                    } else {
                        let (a, b) = (polygon[0][0] <= high, polygon[1][0] <= high);
                        usize::from(a != b) + usize::from(b)
                    };
                    part.rotate_left(first);
                }
                _ => {}
            }
        }
    }
    Ok(slabs)
}

/// How far the farthest of some points is, and the last one that is so far.
fn farthest(span: std::ops::Range<usize>, offset: impl Fn(usize) -> Point) -> Option<(f64, usize)> {
    let squares = span.map(|index| {
        let offset = offset(index);
        (dot(offset, offset), index)
    });
    let farthest = squares.max_by(|a, b| a.0.total_cmp(&b.0));
    farthest.map(|(square, index)| (square.sqrt(), index))
}

/// Drop the vertices of a closed polygon that stray less than half of `CHORD`
/// from the line between the vertices kept around them. A fit places many
/// vertices on a straight stretch, and an outline of many short edges fills
/// less evenly than one of few long ones.
pub(super) fn straighten(polygon: &[Point]) -> Vec<Point> {
    let count = polygon.len();
    if count < 4 {
        return polygon.to_vec();
    }
    // Open the ring at its first vertex and at the one farthest from it.
    let (_, far) = farthest(1..count, |i| minus(polygon[i], polygon[0])).unwrap();
    let mut kept = vec![false; count];
    (kept[0], kept[far]) = (true, true);
    let mut spans = vec![(0, far), (far, count)];
    while let Some((from, to)) = spans.pop() {
        let (first, last) = (polygon[from], polygon[to % count]);
        let along = minus(last, first);
        let reach = dot(along, along);
        let worst = farthest(from + 1..to, |index| {
            let delta = minus(polygon[index], first);
            let share = if reach > 0. {
                (dot(delta, along) / reach).clamp(0., 1.)
            } else {
                0.
            };
            away(delta, along, -share)
        });
        if let Some((distance, index)) = worst
            && distance > CHORD / 2.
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
pub(super) fn split(polygon: &[Point], lines: &[f64], budget: &mut Budget) -> Result<Vec<Point>> {
    if polygon.is_empty() || lines.is_empty() {
        return Ok(polygon.to_vec());
    }
    let mut out = Vec::with_capacity(polygon.len());
    // Adjacent edges share an endpoint. Keep its lower bound and walk
    // only the lines encountered along the next edge, in either direction.
    let mut at = lines.partition_point(|line| *line < polygon[0][0]);
    for (&a, &b) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        out.push(a);
        let start = at;
        while at < lines.len() && lines[at] < b[0] {
            at += 1;
        }
        while at > 0 && lines[at - 1] >= b[0] {
            at -= 1;
        }
        let (mut low, high) = (start.min(at), start.max(at));
        // Both endpoints are already in the polygon.
        while low < high && lines[low] == a[0].min(b[0]) {
            low += 1;
        }
        if low == high {
            continue;
        }
        let crossed = &lines[low..high];
        budget.spend(crossed.len() as f64, 0.)?;
        let cut = |line: &f64| crossing(a, b, *line);
        if a[0] < b[0] {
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
    use nothing_picture::{
        Outline, Pen, Rule,
        vector::{cross, length},
    };

    /// Twice the area, above zero for one that runs clockwise.
    fn area(polygon: &[Point]) -> f64 {
        let next = polygon.iter().cycle().skip(1);
        polygon.iter().zip(next).map(|(&a, &b)| cross(a, b)).sum()
    }

    #[test]
    fn a_polygon_keeps_every_corner_and_no_edge_is_too_long() {
        let mut pen = Pen::default();
        pen.start([0., 0.]);
        pen.line([127., 0.]);
        pen.cubic([140., 0.], [150., 40.], [127., 19.]);
        pen.quad([30., 80.], [0.25, 0.5]);
        pen.close();
        let outline = Outline::Trace(pen.finish(Rule::NonZero));
        let contours = outline.contours();
        let edges = [Route::along(&contours[0]).unwrap()];
        for stride in [0.37, 1.25, 13., 1000.] {
            let made = polygons(&edges, stride);
            assert_eq!(made[0].len() as f64, polygon_points(&edges, stride));
            let next = made[0].iter().cycle().skip(1);
            for (&a, &b) in made[0].iter().zip(next) {
                let far = length(minus(b, a));
                assert!(0. < far && far <= stride + 1e-9, "{stride}: {far}");
            }
            for curve in &contours[0].curves {
                assert!(made[0].contains(&curve.start()), "{stride}");
            }
        }
        // They stand evenly, the same distance apart on each curve.
        let fine = &polygons(&edges, 0.37)[0];
        let mut points = fine.iter().chain(&fine[..1]);
        for (_, [from, to]) in edges[0].curves() {
            let count = ((to - from) / 0.37_f64).ceil();
            for part in 0..count as usize {
                let at = edges[0].at(from + (to - from) * part as f64 / count).at;
                assert!(length(minus(at, *points.next().unwrap())) < 1e-6);
            }
        }
        assert_eq!(points.count(), 1);
    }

    #[test]
    fn seam_crossings_follow_reversals_and_exclude_both_endpoints() -> Result<()> {
        let polygon = [[2., 0.], [-1., 3.], [3., 7.], [3., 8.], [1., 10.]];
        let mut budget = Budget::default();
        let result = split(&polygon, &[0., 1., 2., 3.], &mut budget)?;
        assert_eq!(
            result,
            [
                [2., 0.],
                [1., 1.],
                [0., 2.],
                [-1., 3.],
                [0., 4.],
                [1., 5.],
                [2., 6.],
                [3., 7.],
                [3., 8.],
                [2., 9.],
                [1., 10.]
            ]
        );
        assert_eq!(budget.points, 6.);
        Ok(())
    }

    #[test]
    fn an_upright_edge_on_a_line_crosses_no_line() -> Result<()> {
        let square = [[0., 0.], [4., 0.], [4., 2.], [0., 2.]];
        // The right side lies on the second line.
        let mut budget = Budget::default();
        assert_eq!(
            split(&square, &[2., 4.], &mut budget)?,
            [[0., 0.], [2., 0.], [4., 0.], [4., 2.], [2., 2.], [0., 2.]]
        );
        assert_eq!(budget.points, 2.);
        budget.points = POINTS - 1.;
        assert!(split(&square, &[2., 4.], &mut budget).is_err());
        Ok(())
    }

    #[test]
    fn each_edge_visits_only_contacted_runs() -> Result<()> {
        // A band split into 400 runs, sampled twice per run on each rail.
        // With inclusive cuts each short edge visits at most two runs.
        let upper = (0..=800).map(|x| [f64::from(x), 0.]);
        let lower = (0..=800).rev().map(|x| [f64::from(x), 10.]);
        let band: Vec<Point> = upper.chain(lower).collect();
        let cuts: Vec<f64> = (0..=400).map(|i| 2. * f64::from(i)).collect();
        let mut budget = Budget::default();
        let edges = band.len();
        let slabs = cut_runs(vec![band], &cuts, &mut budget)?;
        assert!(budget.clips <= 2. * edges as f64);
        for slab in slabs {
            assert_eq!(slab.len(), 1);
            assert_eq!(area(&slab[0]), 2. * 2. * 10.);
        }
        let edge = vec![[2., 0.], [2., 1.], [2., 2.]];
        let mut budget = Budget::default();
        cut_runs(vec![edge], &[0., 2., 2., 4.], &mut budget)?;
        assert_eq!(budget.points, 6.);
        Ok(())
    }

    #[test]
    fn run_cuts_preserve_outline_start_and_winding() -> Result<()> {
        // Independent reference: clip each side of each run separately.
        // Exercise edges crossing several cuts, retracing one and touching
        // a corner, from every starting vertex in both windings.
        fn half(polygon: &[Point], x: f64, left: bool) -> Vec<Point> {
            let inside = |p: &Point| if left { p[0] >= x } else { p[0] <= x };
            if polygon.iter().all(inside) {
                return polygon.to_vec();
            }
            let mut out = Vec::new();
            for (i, a) in polygon.iter().enumerate() {
                let b = polygon[(i + 1) % polygon.len()];
                if inside(a) != inside(&b) {
                    let t = (x - a[0]) / (b[0] - a[0]);
                    out.push([x, a[1] + (b[1] - a[1]) * t]);
                }
                if inside(&b) {
                    out.push(b);
                }
            }
            out
        }
        let cuts = [0., 2., 4., 4., 8., 10.];
        let mut polygon = [
            [0., 0.],
            [7., 2.],
            [2., 3.],
            [2., 5.],
            [8., 7.],
            [10., 6.],
            [4., 9.],
        ];
        for _ in 0..2 {
            for _ in 0..polygon.len() {
                let slabs = cut_runs(vec![polygon.to_vec()], &cuts, &mut Budget::default())?;
                for (slab, pair) in slabs.iter().zip(cuts.windows(2)) {
                    let expected = half(&half(&polygon, pair[0], true), pair[1], false);
                    assert_eq!(slab[0], expected);
                }
                polygon.rotate_left(1);
            }
            polygon.reverse();
        }
        Ok(())
    }
}
