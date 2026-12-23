//! Closed polygons: read from an outline, cut, measured and thinned. And how
//! much of that one stroke may ask for.
use super::fit::CHORD;
use anyhow::{Result, ensure};
use skia_safe::{ContourMeasureIter, Path, PathVerb, Point};

/// Most points one brushed stroke may build: fitted outline points,
/// sections, the points of every scattered copy and the corners of the
/// triangles that lay tonal artwork.
pub(in crate::render::ncf) const POINTS: f64 = 16_777_216.;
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

/// How many points `polygons` makes from an outline, counted without
/// making them.
pub(super) fn polygon_points(outline: &Path, stride: f32, split_lines: bool) -> f64 {
    let mut count = 0.;
    for contour in ContourMeasureIter::new(outline, true, Some(4.)) {
        let mut from = 0.;
        for verb in contour.verbs() {
            let to = verb.distance();
            count += if verb.verb() == PathVerb::Line && !split_lines {
                1.
            } else {
                f64::from(((to - from) / stride).ceil().max(1.))
            };
            from = to;
        }
    }
    count
}

/// Closed polygons of an outline, one per contour. A fill closes a contour
/// that is left open. Curves have no edge longer than `stride`, and neither
/// do lines when `split_lines` is set. Every vertex between two path
/// segments is kept, so sharp tips survive.
pub(super) fn polygons(outline: &Path, stride: f32, split_lines: bool) -> Vec<Vec<Point>> {
    let mut polygons = Vec::new();
    for contour in ContourMeasureIter::new(outline, true, Some(4.)) {
        let mut points = Vec::new();
        let mut from = 0.;
        for verb in contour.verbs() {
            let to = verb.distance();
            let pieces = if verb.verb() == PathVerb::Line && !split_lines {
                1
            } else {
                ((to - from) / stride).ceil().max(1.) as usize
            };
            // A measured line consists of one segment. Its interior needs
            // neither another segment search nor a normalized tangent.
            // At a join (even by rounding) the preceding verb owns the point.
            let line = match verb.points() {
                &[a, b] if verb.verb() == PathVerb::Line => Some((a, b - a)),
                _ => None,
            };
            for piece in 0..pieces {
                let distance = from + (to - from) * piece as f32 / pieces as f32;
                if let Some((a, delta)) = line
                    && distance > from
                    && distance <= to
                {
                    points.push(a + delta * ((distance - from) / (to - from)));
                } else if let Some((point, _)) = contour.pos_tan(distance) {
                    points.push(point);
                }
            }
            from = to;
        }
        polygons.push(points);
    }
    polygons
}

/// Twice-signed area is positive for a polygon that runs clockwise on a
/// y-down canvas.
pub(super) fn area(polygon: &[Point]) -> f32 {
    let mut sum = 0.;
    for (index, a) in polygon.iter().enumerate() {
        let b = polygon[(index + 1) % polygon.len()];
        sum += a.x * b.y - b.x * a.y;
    }
    sum
}

/// Whether a closed polygon encloses a point, by the even-odd rule.
pub(super) fn contains(polygon: &[Point], point: Point) -> bool {
    let mut inside = false;
    for (index, a) in polygon.iter().enumerate() {
        let b = polygon[(index + 1) % polygon.len()];
        if (a.y > point.y) != (b.y > point.y)
            && point.x < a.x + (b.x - a.x) * (point.y - a.y) / (b.y - a.y)
        {
            inside = !inside;
        }
    }
    inside
}

/// Visit each directed edge once, sending it only to the runs it meets.
/// Entries and exits lie exactly on the cut, so connecting them in the
/// winding order of the source polygon closes each clipped polygon. A
/// point on a cut belongs to both neighbors, including a vertical edge.
pub(super) fn cut_runs(
    polygons: Vec<Vec<Point>>,
    cuts: &[f32],
    budget: &mut Budget,
) -> Result<Vec<Vec<Vec<Point>>>> {
    let count = cuts.len() - 1;
    if count == 1
        && polygons
            .iter()
            .flatten()
            .all(|p| p.x >= cuts[0] && p.x <= cuts[1])
    {
        return Ok(vec![polygons]);
    }
    let mut slabs = vec![Vec::new(); count];
    let mut owner = vec![None; count];
    for (id, polygon) in polygons.into_iter().enumerate() {
        let mut touched = Vec::new();
        let (mut left, mut right) = (f32::INFINITY, f32::NEG_INFINITY);
        for (index, &a) in polygon.iter().enumerate() {
            let b = polygon[(index + 1) % polygon.len()];
            left = left.min(a.x);
            right = right.max(a.x);
            let first = cuts[1..].partition_point(|x| *x < a.x.min(b.x));
            let end = cuts[..count].partition_point(|x| *x <= a.x.max(b.x));
            if first >= end {
                continue;
            }
            budget.spend(0., (end - first) as f64)?;
            let crossing = |a: Point, b: Point, x| {
                Point::new(x, a.y + (b.y - a.y) * ((x - a.x) / (b.x - a.x)))
            };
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
                let start = if a.x < low { crossing(a, b, low) } else { a };
                let finish = if b.x < low { crossing(a, b, low) } else { b };
                if a.x < low {
                    budget.spend(1., 0.)?;
                    part.push(start);
                }
                if a.x > high || b.x > high {
                    budget.spend(1., 0.)?;
                    part.push(crossing(start, finish, high));
                }
                if b.x <= high {
                    // A vertex right on a cut already belongs to the
                    // preceding run. Charge each extra copy, including
                    // when several cuts round to the same coordinate.
                    if b.x < low || (run > 0 && b.x == low) {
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
                    let first = if polygon[0].x < low {
                        // The first point surviving the low cut is an entry.
                        1
                    } else {
                        let (a, b) = (polygon[0].x <= high, polygon[1].x <= high);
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

/// Last maximum by rounded SkPoint length. Walk backwards so equal lengths
/// never win, including unequal squares that round to the same square root.
fn farthest(span: std::ops::Range<usize>, offset: impl Fn(usize) -> Point) -> Option<(f32, usize)> {
    let mut largest = -1.;
    let mut best = None;
    for index in span.rev() {
        let v = offset(index);
        let square = v.dot(v);
        if square <= largest {
            continue;
        }
        let length = if square.is_finite() {
            largest = square;
            square.sqrt()
        } else {
            // Skia widens overflowing products before taking the root.
            v.length()
        };
        if best.is_none_or(|(max, _)| length.total_cmp(&max).is_gt()) {
            best = Some((length, index));
        }
    }
    best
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
    let (_, far) = farthest(1..count, |i| polygon[i] - polygon[0]).unwrap();
    let mut kept = vec![false; count];
    (kept[0], kept[far]) = (true, true);
    let mut spans = vec![(0, far), (far, count)];
    while let Some((from, to)) = spans.pop() {
        let (first, last) = (polygon[from], polygon[to % count]);
        let along = last - first;
        let reach = along.dot(along);
        let worst = farthest(from + 1..to, |index| {
            let delta = polygon[index] - first;
            let share = if reach > 0. {
                (delta.dot(along) / reach).clamp(0., 1.)
            } else {
                0.
            };
            delta - along * share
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
pub(super) fn split(polygon: &[Point], lines: &[f32], budget: &mut Budget) -> Result<Vec<Point>> {
    if polygon.is_empty() || lines.is_empty() {
        return Ok(polygon.to_vec());
    }
    let mut out = Vec::with_capacity(polygon.len());
    // Adjacent edges share an endpoint. Keep its lower bound and walk
    // only the lines encountered along the next edge, in either direction.
    let mut at = lines.partition_point(|line| *line < polygon[0].x);
    for (a, b) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        out.push(*a);
        let start = at;
        while at < lines.len() && lines[at] < b.x {
            at += 1;
        }
        while at > 0 && lines[at - 1] >= b.x {
            at -= 1;
        }
        let (mut low, high) = (start.min(at), start.max(at));
        // Both endpoints are already in the polygon.
        while low < high && lines[low] == a.x.min(b.x) {
            low += 1;
        }
        if low == high {
            continue;
        }
        let crossed = &lines[low..high];
        budget.spend(crossed.len() as f64, 0.)?;
        let cut = |line: &f32| Point::new(*line, a.y + (b.y - a.y) * (*line - a.x) / (b.x - a.x));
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

    #[test]
    fn line_samples_match_measured_positions_including_joins() {
        let path =
            Path::from_svg("M0 0H127V19H0Z M4.3 2.1L37.2 9.4Q30 0 42 22L0.2 0.7Z M0 0H4096V0.003")
                .unwrap();
        let bits = |p: Point| [p.x.to_bits(), p.y.to_bits()];
        for stride in [0.37, 1.25, 13.] {
            let rings = polygons(&path, stride, true);
            for (ring, contour) in rings
                .iter()
                .zip(ContourMeasureIter::new(&path, true, Some(4.)))
            {
                let mut expected = Vec::new();
                let mut from = 0.;
                for verb in contour.verbs() {
                    let to = verb.distance();
                    let pieces = ((to - from) / stride).ceil().max(1.) as usize;
                    for i in 0..pieces {
                        let distance = from + (to - from) * i as f32 / pieces as f32;
                        expected.push(bits(contour.pos_tan(distance).unwrap().0));
                    }
                    from = to;
                }
                assert!(ring.iter().copied().map(bits).eq(expected));
            }
        }
    }

    #[test]
    fn farthest_keeps_the_last_rounded_tie_and_handles_overflow() {
        let first = Point::new(1., f32::EPSILON.sqrt());
        let second = Point::new(1., 0.);
        assert!(first.dot(first) > second.dot(second));
        assert_eq!(first.length(), second.length());
        let offsets = [first, second, Point::new(2e20, 0.), Point::new(1e20, 0.)];
        for end in 0..=offsets.len() {
            let expected = (0..end)
                .map(|i| (offsets[i].length(), i))
                .max_by(|a, b| a.0.total_cmp(&b.0));
            assert_eq!(farthest(0..end, |i| offsets[i]), expected);
        }
    }

    #[test]
    fn seam_crossings_follow_reversals_and_exclude_both_endpoints() -> Result<()> {
        let polygon = [(2., 0.), (-1., 3.), (3., 7.), (3., 8.), (1., 10.)].map(Point::from);
        let mut budget = Budget::default();
        let result = split(&polygon, &[0., 1., 2., 3.], &mut budget)?;
        assert_eq!(
            result,
            [
                (2., 0.),
                (1., 1.),
                (0., 2.),
                (-1., 3.),
                (0., 4.),
                (1., 5.),
                (2., 6.),
                (3., 7.),
                (3., 8.),
                (2., 9.),
                (1., 10.)
            ]
            .map(Point::from)
        );
        assert_eq!(budget.points, 6.);
        Ok(())
    }

    #[test]
    fn an_upright_edge_on_a_line_crosses_no_line() -> Result<()> {
        let square = [
            Point::new(0., 0.),
            Point::new(4., 0.),
            Point::new(4., 2.),
            Point::new(0., 2.),
        ];
        // The right side lies on the second line.
        let mut budget = Budget::default();
        assert_eq!(
            split(&square, &[2., 4.], &mut budget)?,
            [(0., 0.), (2., 0.), (4., 0.), (4., 2.), (2., 2.), (0., 2.)].map(Point::from)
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
        let upper = (0..=800).map(|x| Point::new(x as f32, 0.));
        let lower = (0..=800).rev().map(|x| Point::new(x as f32, 10.));
        let band: Vec<_> = upper.chain(lower).collect();
        let cuts: Vec<_> = (0..=400).map(|i| 2. * i as f32).collect();
        let mut budget = Budget::default();
        let edges = band.len();
        let slabs = cut_runs(vec![band], &cuts, &mut budget)?;
        assert!(budget.clips <= 2. * edges as f64);
        for slab in slabs {
            assert_eq!(slab.len(), 1);
            assert_eq!(area(&slab[0]), 2. * 2. * 10.);
        }
        let edge = vec![Point::new(2., 0.), Point::new(2., 1.), Point::new(2., 2.)];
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
        fn half(polygon: &[Point], x: f32, left: bool) -> Vec<Point> {
            let inside = |p: &Point| if left { p.x >= x } else { p.x <= x };
            if polygon.iter().all(inside) {
                return polygon.to_vec();
            }
            let mut out = Vec::new();
            for (i, a) in polygon.iter().enumerate() {
                let b = polygon[(i + 1) % polygon.len()];
                if inside(a) != inside(&b) {
                    let t = (x - a.x) / (b.x - a.x);
                    out.push(Point::new(x, a.y + (b.y - a.y) * t));
                }
                if inside(&b) {
                    out.push(b);
                }
            }
            out
        }
        let cuts = [0., 2., 4., 4., 8., 10.];
        let mut polygon = [
            (0., 0.),
            (7., 2.),
            (2., 3.),
            (2., 5.),
            (8., 7.),
            (10., 6.),
            (4., 9.),
        ]
        .map(Point::from);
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
