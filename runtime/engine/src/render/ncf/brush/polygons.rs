//! Closed polygons: read from the edge of an artwork, cut and thinned. And how
//! much of that one stroke may ask for.
use super::fit::CHORD;
use anyhow::{Result, ensure};
use nothing_picture::{
    Point, Route,
    vector::{away, cross, length, minus, right},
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
        for (index, &a) in polygon.iter().enumerate() {
            let b = polygon[(index + 1) % polygon.len()];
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
    }
    Ok(slabs)
}

/// How far a vertex that is left out may lie beside the line that takes its
/// place.
const ASIDE: f64 = CHORD / 2.;

/// The ways from a vertex that pass near all vertices after it.
struct Ahead {
    from: Point,
    /// The first and the last of them, clockwise. All are open as long as the
    /// vertices are near `from` itself.
    ways: Option<[Point; 2]>,
    farthest: f64,
}

impl Ahead {
    fn of(from: Point) -> Self {
        Self {
            from,
            ways: None,
            farthest: 0.,
        }
    }

    /// Whether a line that ends at a vertex passes near all those before it.
    fn reaches(&self, vertex: Point) -> bool {
        let to = minus(vertex, self.from);
        self.ways.is_none_or(|[first, last]| {
            cross(first, to) >= 0. && cross(to, last) >= 0. && length(to) >= self.farthest
        })
    }

    /// Leave only those open that pass near this vertex, too.
    fn pass(&mut self, vertex: Point) {
        let to = minus(vertex, self.from);
        let far = length(to);
        if far <= ASIDE {
            return;
        }
        // The ways that touch a circle around it.
        let along = to.map(|at| at * (far * far - ASIDE * ASIDE).sqrt());
        let touching = [-ASIDE, ASIDE].map(|aside| away(along, right(to), aside));
        let [first, last] = self.ways.unwrap_or(touching);
        self.ways = Some([
            if cross(first, touching[0]) > 0. {
                touching[0]
            } else {
                first
            },
            if cross(touching[1], last) > 0. {
                touching[1]
            } else {
                last
            },
        ]);
        self.farthest = far;
    }
}

/// Drop the vertices of a closed polygon that stray less than half of `CHORD`
/// from the line between the vertices kept around them. A fit places many
/// vertices on a straight stretch, and an outline of many short edges fills
/// less evenly than one of few long ones.
///
/// One walk around the polygon finds them, however many there are.
pub(super) fn straighten(polygon: &[Point]) -> Vec<Point> {
    let Some(&start) = polygon.first() else {
        return Vec::new();
    };
    let mut kept = vec![start];
    let (mut ahead, mut last) = (Ahead::of(start), start);
    for &vertex in polygon[1..].iter().chain([&start]) {
        if !ahead.reaches(vertex) {
            kept.push(last);
            ahead = Ahead::of(last);
        }
        ahead.pass(vertex);
        last = vertex;
    }
    kept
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
    use nothing_picture::{Outline, Pen, Rule, vector::dot};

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
    fn run_cuts_keep_the_order_of_an_outline() -> Result<()> {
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
                    let mut expected = half(&half(&polygon, pair[0], true), pair[1], false);
                    // It may begin at any of its points.
                    let is_same = (0..expected.len()).any(|_| {
                        expected.rotate_left(1);
                        slab[0] == expected
                    });
                    assert!(is_same, "{:?} against {expected:?}", slab[0]);
                }
                polygon.rotate_left(1);
            }
            polygon.reverse();
        }
        Ok(())
    }

    /// How far a point is from a line between two others.
    fn beside(point: Point, [a, b]: [Point; 2]) -> f64 {
        let (along, to) = (minus(b, a), minus(point, a));
        let reach = dot(along, along);
        let share = if reach > 0. {
            (dot(to, along) / reach).clamp(0., 1.)
        } else {
            0.
        };
        length(away(to, along, -share))
    }

    #[test]
    fn a_vertex_that_goes_lies_beside_the_line_that_takes_its_place() {
        let mut state = 9_u64;
        let mut next = || {
            state = state.wrapping_mul(6_364_136_223_846_793_005);
            state = state.wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) as f64 / f64::from(1_u32 << 31)
        };
        for number in 0..400 {
            // A walk with steps far shorter, about as long and far longer than
            // what may be left out. Some turn back on themselves.
            let step = 0.0005 * 8_f64.powi(number % 6);
            let mut at = [0.; 2];
            let mut turn = 0.;
            let polygon: Vec<Point> = (0..300)
                .map(|_| {
                    let here = at;
                    turn += (next() - 0.5) * [0., 0.02, 0.5, 4.][number as usize % 4];
                    let back = if next() < 0.02 { -1. } else { 1. };
                    at = away(at, [f64::cos(turn), f64::sin(turn)], step * back * next());
                    here
                })
                .collect();
            let kept = straighten(&polygon);
            assert_eq!(kept[0], polygon[0]);
            let mut from = 0;
            for (index, &a) in kept.iter().enumerate() {
                let b = kept[(index + 1) % kept.len()];
                let to = (from + 1..polygon.len()).find(|&to| polygon[to] == b);
                let to = to.unwrap_or(polygon.len());
                for &gone in &polygon[from..to] {
                    assert!(beside(gone, [a, b]) <= ASIDE * (1. + 1e-9), "{number}");
                }
                from = to;
            }
            assert_eq!(from, polygon.len(), "{number}");
        }
    }

    #[test]
    fn a_straight_side_of_many_steps_becomes_one_line() {
        // A tall box in steps of half a unit, far from zero.
        let corners = [[1e6, 2e6], [1e6 + 3., 2e6], [1e6 + 3., 2.5e6], [1e6, 2.5e6]];
        let mut polygon = Vec::new();
        for (index, &a) in corners.iter().enumerate() {
            let side = minus(corners[(index + 1) % 4], a);
            let count = (length(side) / 0.5) as usize;
            polygon.extend((0..count).map(|at| away(a, side, at as f64 / count as f64)));
        }
        assert!(polygon.len() > 2_000_000);
        assert_eq!(straighten(&polygon), corners);
    }

    #[test]
    fn a_comb_with_many_teeth_is_walked_once() {
        // Each tooth is a little shorter than the one before it. Cutting where
        // a vertex is farthest from the line between the ends takes off one at
        // a time, and looks at all others again.
        let count = 400_000;
        let polygon: Vec<Point> = (0..count)
            .map(|at| [f64::from(at), f64::from(at % 2 * (count - at)) * 0.01])
            .collect();
        assert_eq!(straighten(&polygon).len(), polygon.len());
    }
}
