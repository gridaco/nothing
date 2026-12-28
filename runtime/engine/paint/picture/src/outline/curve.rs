//! One line or curve of an outline.
use crate::{
    Place,
    vector::{Point, away, cross, dot, length, minus},
};

/// A line or a curve between two points.
///
/// A share from 0 to 1 says where something is on it. That is no share of its
/// length, which only a [`Route`](crate::Route) knows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    /// Two to four points, each with its weight and multiplied by it.
    points: [[f64; 3]; 4],
    count: usize,
}

/// More lines than this for one curve show nothing that fewer don't.
const MOST: f64 = 16_384.;

/// Numbers round. A curve that moves less than this share of how far it is from
/// zero doesn't move.
const ROUNDED: f64 = 1e-12;

impl Curve {
    fn new(points: &[[f64; 3]]) -> Self {
        let mut all = [[0.; 3]; 4];
        all[..points.len()].copy_from_slice(points);
        Self {
            points: all,
            count: points.len(),
        }
    }

    pub fn line(from: Point, to: Point) -> Self {
        Self::new(&[from, to].map(plain))
    }

    /// A parabola with one point that pulls it.
    pub fn quad(from: Point, bend: Point, to: Point) -> Self {
        Self::new(&[from, bend, to].map(plain))
    }

    /// An arc of an ellipse, a parabola or a hyperbola. The weight says how hard
    /// the point in the middle pulls it, and is above zero.
    pub fn conic(from: Point, bend: Point, to: Point, weight: f64) -> Self {
        let [x, y] = bend;
        Self::new(&[plain(from), [x * weight, y * weight, weight], plain(to)])
    }

    pub fn cubic(from: Point, leave: Point, arrive: Point, to: Point) -> Self {
        Self::new(&[from, leave, arrive, to].map(plain))
    }

    /// Its points, each with its weight and multiplied by it. It stays between
    /// them.
    pub(crate) fn points(&self) -> &[[f64; 3]] {
        &self.points[..self.count]
    }

    /// The points themselves.
    pub fn frame(&self) -> impl DoubleEndedIterator<Item = Point> {
        self.points().iter().map(place)
    }

    /// Four points, whatever it has. The last one is there more than once.
    fn four(&self) -> [Point; 4] {
        std::array::from_fn(|n| place(&self.points[n.min(self.count - 1)]))
    }

    pub fn is_line(&self) -> bool {
        self.count == 2
    }

    pub fn start(&self) -> Point {
        place(&self.points[0])
    }

    pub fn end(&self) -> Point {
        place(&self.points[self.count - 1])
    }

    /// Whether it is anywhere.
    pub(crate) fn is_finite(&self) -> bool {
        self.frame().flatten().all(f64::is_finite)
    }

    pub fn at(&self, share: f64) -> Point {
        place(&self.sum(share))
    }

    /// Its points, each as often as it counts at a share.
    fn sum(&self, share: f64) -> [f64; 3] {
        let [a, b, c, d] = &self.points;
        let rest = 1. - share;
        let often = match self.count {
            2 => [rest, share, 0., 0.],
            3 => [rest * rest, 2. * rest * share, share * share, 0.],
            _ => [
                rest * rest * rest,
                3. * rest * rest * share,
                3. * rest * share * share,
                share * share * share,
            ],
        };
        let sum = |n: usize| often[0] * a[n] + often[1] * b[n] + often[2] * c[n] + often[3] * d[n];
        [sum(0), sum(1), sum(2)]
    }

    /// What runs from one share to another. If the second one is less, it runs
    /// back.
    pub fn part(&self, from: f64, to: f64) -> Self {
        let mut part = *self;
        let last = self.count - 1;
        part.points[0] = self.sum(from);
        part.points[last] = self.sum(to);
        // A point between the ends brings each step nearer by the share of one
        // of them.
        for (number, point) in part.points[..last].iter_mut().enumerate().skip(1) {
            let mut points = self.points;
            for step in 0..last {
                let share = if step < number { to } else { from };
                for at in 0..last - step {
                    points[at] = mix(points[at], points[at + 1], share);
                }
            }
            *point = points[0];
        }
        part
    }

    pub(crate) fn halves(&self) -> [Self; 2] {
        [self.part(0., 0.5), self.part(0.5, 1.)]
    }

    pub fn back(&self) -> Self {
        let mut back = *self;
        back.points[..self.count].reverse();
        back
    }

    /// The same with other ends.
    pub(crate) fn between(&self, from: Point, to: Point) -> Self {
        let mut curve = *self;
        for (number, end) in [(0, from), (self.count - 1, to)] {
            let weight = self.points[number][2];
            curve.points[number] = [end[0] * weight, end[1] * weight, weight];
        }
        curve
    }

    /// The same in the units of what holds the thing that it belongs to.
    pub fn placed(&self, place: &Place) -> Self {
        self.mapped([place.across, place.down])
    }

    /// Each point as two sums `a x + b y + c`, one across and one down.
    pub(crate) fn mapped(&self, rows: [[f64; 3]; 2]) -> Self {
        let mut curve = *self;
        for point in &mut curve.points[..self.count] {
            let [x, y, weight] = *point;
            let along = |[a, b, c]: [f64; 3]| a * x + b * y + c * weight;
            *point = [along(rows[0]), along(rows[1]), weight];
        }
        curve
    }

    /// The way it moves at a share, and how far in all if it went on so.
    pub(crate) fn speed(&self, share: f64) -> Point {
        let [a, b, c, d] = &self.points;
        let rest = 1. - share;
        // How often each step from one point to the next one counts.
        let often = match self.count {
            2 => [1., 0., 0.],
            3 => [rest, share, 0.],
            _ => [rest * rest, 2. * rest * share, share * share],
        };
        let steps = (self.count - 1) as f64;
        // How its sum grows.
        let grows = |n: usize| {
            let step = |from: &[f64; 3], to: &[f64; 3]| to[n] - from[n];
            steps * (often[0] * step(a, b) + often[1] * step(b, c) + often[2] * step(c, d))
        };
        let [across, down] = [grows(0), grows(1)];
        // Only a conic has a point that is heavier than another one.
        if self.count != 3 || a[2] == b[2] && b[2] == c[2] {
            return [across / a[2], down / a[2]];
        }
        let [x, y, weight] = self.sum(share);
        let heavier = grows(2) / weight;
        [
            (across - x * heavier) / weight,
            (down - y * heavier) / weight,
        ]
    }

    /// Which way it goes at a share, one unit long. Where it stands still for a
    /// moment that is how it goes on, and at its end how it got there. `None`
    /// if it is only a point.
    pub fn way(&self, share: f64) -> Option<Point> {
        let least = ROUNDED * self.frame().flatten().fold(0., |far, at| at.abs().max(far));
        let unit = |way: Point| {
            let far = length(way);
            (far > least).then(|| way.map(|step| step / far))
        };
        unit(self.speed(share)).or_else(|| {
            if share < 1. {
                let rest = self.part(share, 1.);
                let start = rest.start();
                rest.frame().find_map(|point| unit(minus(point, start)))
            } else {
                let end = self.end();
                self.frame().rev().find_map(|point| unit(minus(end, point)))
            }
        })
    }

    /// How fast it turns at its start, in radians for all of it, clockwise.
    pub(crate) fn turning(&self) -> f64 {
        let points = self.four();
        let [first, second, third] = [0, 1, 2].map(|n| minus(points[n + 1], points[n]));
        let turning = |a: Point, b: Point| cross(a, b) / dot(a, a);
        match self.count {
            2 => 0.,
            3 => turning(first, second) * self.points[2][2] / self.points[1][2],
            // It starts slowly if two of its points are the same.
            _ if first == [0.; 2] => turning(second, third) / 2.,
            _ => turning(first, second) * 2.,
        }
    }

    /// The shares between which it bends one way all the time.
    pub(crate) fn pieces(&self) -> Vec<[f64; 2]> {
        let points: Vec<Point> = self.frame().collect();
        let mut cuts = vec![0., 1.];
        if let &[a, b, c, d] = &points[..] {
            // How it bends is a sum of three parts, like how far it goes along
            // a way.
            let [first, middle, last] = [minus(b, a), minus(c, b), minus(d, c)];
            let bends = [
                cross(first, middle),
                cross(first, last),
                cross(middle, last),
            ];
            let turns = roots(bends[0], bends[1], bends[2]);
            cuts.extend(turns.into_iter().filter(|&share| 0. < share && share < 1.));
            cuts.sort_by(f64::total_cmp);
        }
        let pieces = cuts.windows(2).map(|ends| [ends[0], ends[1]]);
        pieces.filter(|[from, to]| from < to).collect()
    }

    /// The weight of a point in the middle if those at the ends are one.
    pub(crate) fn pull(&self) -> f64 {
        let [before, here, after] = [0, 1, 2].map(|at| self.points[at][2]);
        here / (before * after).sqrt()
    }

    /// How far the straight edges of a sampled path may stray, in its
    /// local units. Use the same steps across a power-of-two range of
    /// scales so a painter can keep a cut as the path moves.
    pub fn tolerance(place: &Place) -> f64 {
        // Beyond these scales nothing can be seen or told apart.
        let power = place.stretch().log2().ceil().clamp(-64., 64.) as i32;
        (1. / 64.) / 2_f64.powi(power)
    }

    /// How many even steps follow it so closely that no line between them
    /// strays farther than this.
    pub fn steps(&self, stray: f64) -> usize {
        let [a, b, c, d] = self.four();
        let needed = match self.count {
            2 => 1.,
            3 if self.pull() == 1. => (bent(a, b, c) / (4. * stray)).sqrt(),
            3 => conic_steps([a, b, c], self.pull(), stray),
            _ => (0.75 * bent(a, b, c).max(bent(b, c, d)) / stray).sqrt(),
        };
        // A curve with a point that isn't finite is dropped later.
        needed.ceil().clamp(1., MOST) as usize
    }

    /// Split a run of two or more equal steps at one of its vertices.
    /// Both parts keep exactly the chords of the original curve.
    pub(crate) fn split_steps(&self, steps: usize) -> [(Self, usize); 2] {
        debug_assert!(steps >= 2);
        let left = steps / 2;
        let t = left as f64 / steps as f64;
        // Both parts use the same interpolation triangle. Its first and
        // last points at each level give their respective controls. Use
        // the same polynomial sum as `part` for the shared vertex.
        let last = self.count - 1;
        let [mut a, mut b] = [*self; 2];
        let mut points = self.points;
        for level in 1..last {
            for i in 0..=last - level {
                points[i] = mix(points[i], points[i + 1], t);
            }
            a.points[level] = points[0];
            b.points[last - level] = points[last - level];
        }
        a.points[last] = self.sum(t);
        b.points[0] = a.points[last];
        [(a, left), (b, steps - left)]
    }

    /// The least and the most of a sum on it: `a x + b y + c`.
    pub fn reach(&self, [a, b, c]: [f64; 3]) -> [f64; 2] {
        let mut ends = [f64::INFINITY, f64::NEG_INFINITY];
        for share in [0., 1.].into_iter().chain(self.turns([a, b])) {
            let [x, y] = self.at(share);
            let sum = a * x + b * y + c;
            ends = [ends[0].min(sum), ends[1].max(sum)];
        }
        ends
    }

    /// The shares at which it turns back along a way, between its ends.
    pub(crate) fn turns(&self, way: Point) -> impl Iterator<Item = f64> + use<> {
        // Along one way it is a fraction of two sums. Where it turns back, a sum
        // of three parts is zero: the first one times the square of what is left
        // of the curve, the second one times both shares, and the third one
        // times the square of what is done.
        let far = self.points.map(|[x, y, _]| dot([x, y], way));
        let weight = |at: usize| self.points[at][2];
        let apart = |a: usize, b: usize| far[b] * weight(a) - far[a] * weight(b);
        let turns = match self.count {
            3 => roots(apart(0, 1), apart(0, 2), apart(1, 2)),
            4 => roots(apart(0, 1), 2. * apart(1, 2), apart(2, 3)),
            _ => [f64::NAN; 2],
        };
        turns.into_iter().filter(|&share| 0. < share && share < 1.)
    }
}

fn plain([x, y]: Point) -> [f64; 3] {
    [x, y, 1.]
}

fn place([x, y, weight]: &[f64; 3]) -> Point {
    [x / weight, y / weight]
}

fn mix(a: [f64; 3], b: [f64; 3], share: f64) -> [f64; 3] {
    [0, 1, 2].map(|n| a[n] * (1. - share) + b[n] * share)
}

/// How far three points are from lying evenly on a line.
fn bent(a: Point, b: Point, c: Point) -> f64 {
    length([0, 1].map(|axis| a[axis] - 2. * b[axis] + c[axis]))
}

/// J. Zheng and T. Sederberg, "Estimating Tessellation Parameter Intervals for
/// Rational Curves and Surfaces", ACM Transactions on Graphics 19(1), 2000.
fn conic_steps(points: [Point; 3], weight: f64, stray: f64) -> f64 {
    let middle = [0, 1].map(|axis| {
        let [a, b, c] = points.map(|point| point[axis]);
        (a.min(b).min(c) + a.max(b).max(c)) / 2.
    });
    let [from, bend, to] = points.map(|point| minus(point, middle));
    let farthest = length(from).max(length(bend)).max(length(to));
    let second = [0, 1].map(|axis| from[axis] - 2. * weight * bend[axis] + to[axis]);
    let shift = (farthest / stray - 1.).max(0.) * (2. - 2. * weight).abs();
    ((length(second) / stray + shift) / (4. * weight.min(1.))).sqrt()
}

/// How much of the way is done where such a sum is zero.
fn roots(first: f64, both: f64, last: f64) -> [f64; 2] {
    let half = -(both + (both * both - 4. * first * last).sqrt().copysign(both)) / 2.;
    // Done, for each part that is left.
    [half / last, first / half].map(|ratio| {
        if ratio.is_infinite() {
            1.
        } else {
            ratio / (1. + ratio)
        }
    })
}

/// The arc of a circle around a middle. It begins as far from it as `from` says
/// and goes on for so many radians, clockwise. Each part is a quarter at most.
pub(super) fn arc(middle: Point, from: Point, turn: f64) -> impl Iterator<Item = Curve> {
    let count = (turn.abs() / std::f64::consts::FRAC_PI_2 - 1e-9)
        .ceil()
        .max(1.);
    let half = turn / count / 2.;
    let way = move |number: f64| {
        let (sine, cosine) = (turn * number / count).sin_cos();
        [
            from[0] * cosine - from[1] * sine,
            from[0] * sine + from[1] * cosine,
        ]
    };
    (0..count as usize).map(move |number| {
        let number = number as f64;
        let ends = [number, number + 1.].map(|end| away(middle, way(end), 1.));
        let bend = away(middle, way(number + 0.5), 1. / half.cos());
        Curve::conic(ends[0], bend, ends[1], half.cos())
    })
}

/// The same curves from their end to their start.
pub(super) fn back(curves: &[Curve]) -> Vec<Curve> {
    curves.iter().rev().map(Curve::back).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, TAU};

    /// One of each kind.
    fn curves() -> [Curve; 5] {
        [
            Curve::line([1., 2.], [5., -3.]),
            Curve::quad([0., 0.], [4., 8.], [10., 1.]),
            Curve::conic([10., 0.], [10., 10.], [0., 10.], FRAC_1_SQRT_2),
            Curve::conic([3., 1.], [9., 4.], [2., 8.], 2.5),
            Curve::cubic([0., 0.], [9., 1.], [-3., 6.], [7., 7.]),
        ]
    }

    #[test]
    fn splitting_at_a_vertex_keeps_both_parts_exact() {
        for curve in curves() {
            for n in [2, 3, 5, 64, 113, 16384] {
                let [(a, i), (b, j)] = curve.split_steps(n);
                let t = i as f64 / n as f64;
                assert_eq!(i + j, n);
                assert_eq!(a, curve.part(0., t));
                assert_eq!(b, curve.part(t, 1.));
            }
        }
    }

    fn near(a: Point, b: Point, off: f64) -> bool {
        length(minus(a, b)) <= off
    }

    #[test]
    fn a_part_runs_along_the_whole() {
        for curve in curves() {
            for (from, to) in [(0., 1.), (0.2, 0.7), (0.9, 0.1), (1., 0.)] {
                let part = curve.part(from, to);
                assert_eq!([part.start(), part.end()], [from, to].map(|t| curve.at(t)));
                for step in 0..=10 {
                    let share = f64::from(step) / 10.;
                    let whole = curve.at(from + (to - from) * share);
                    let part = part.at(share);
                    assert!(near(part, whole, 1e-12), "{part:?} is not {whole:?}");
                }
            }
            assert_eq!(curve.part(0., 1.), curve);
            assert_eq!(curve.back().at(0.25), curve.at(0.75));
        }
    }

    #[test]
    fn a_curve_goes_where_its_speed_says() {
        for curve in curves() {
            for step in 1..20 {
                let share = f64::from(step) / 20.;
                let [before, after] = [-1e-6, 1e-6].map(|by| curve.at(share + by));
                let speed = minus(after, before).map(|way| way / 2e-6);
                assert!(near(curve.speed(share), speed, 1e-6), "{curve:?} {share}");
            }
        }
    }

    #[test]
    fn a_curve_that_stands_still_still_has_a_way() {
        // Two of its points are the same, at either end.
        let slow = Curve::cubic([0., 0.], [0., 0.], [0., 4.], [3., 4.]);
        assert_eq!(slow.way(0.), Some([0., 1.]));
        let slow = Curve::cubic([0., 0.], [0., 4.], [3., 4.], [3., 4.]);
        assert_eq!(slow.way(1.), Some([1., 0.]));
        // It turns on the spot, and goes back the way it came.
        let folded = Curve::quad([0., 0.], [8., 0.], [0., 0.]);
        assert_eq!(folded.way(0.5), Some([-1., 0.]));
        assert_eq!(folded.part(0., 0.5).way(1.), Some([1., 0.]));
        let point = Curve::cubic([2., 1.], [2., 1.], [2., 1.], [2., 1.]);
        assert_eq!([0., 0.5, 1.].map(|share| point.way(share)), [None; 3]);
    }

    #[test]
    fn a_curve_reaches_as_far_as_its_farthest_point() {
        for curve in curves() {
            for sum in [[1., 0., 0.], [0., 1., 3.], [2., -1., 0.]] {
                let [a, b, c] = sum;
                let along = (0..=4000).map(|step| {
                    let [x, y] = curve.at(f64::from(step) / 4000.);
                    a * x + b * y + c
                });
                let seen = along.fold([f64::INFINITY, f64::NEG_INFINITY], |[min, max], at| {
                    [min.min(at), max.max(at)]
                });
                let [least, most] = curve.reach(sum);
                assert!(least <= seen[0] && seen[0] - least < 1e-5, "{curve:?}");
                assert!(most >= seen[1] && most - seen[1] < 1e-5, "{curve:?}");
            }
        }
    }

    #[test]
    fn an_arc_is_round() {
        for turn in [0.1, FRAC_PI_2, -2., 3.1, -TAU] {
            let parts: Vec<_> = arc([5., -2.], [0., 3.], turn).collect();
            assert_eq!(parts.len(), (turn.abs() / FRAC_PI_2).ceil() as usize);
            assert!(near(parts[0].start(), [5., 1.], 1e-12));
            let (sine, cosine) = turn.sin_cos();
            let end = [5. - 3. * sine, -2. + 3. * cosine];
            assert!(near(parts[parts.len() - 1].end(), end, 1e-12));
            for part in parts {
                for step in 0..=8 {
                    let from = minus(part.at(f64::from(step) / 8.), [5., -2.]);
                    assert!((length(from) - 3.).abs() < 1e-12);
                }
            }
        }
    }
}
