//! How long a contour is, and what lies how far along it.
use super::{Contour, Curve};
use crate::vector::{Point, dot, length, minus};

/// A contour with the distances along it.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    curves: Vec<Curve>,
    /// How each curve leaves and how it arrives.
    ways: Vec<[Point; 2]>,
    spans: Vec<Span>,
    /// A distance that is no farther than this from a joint is meant to be on it.
    rounded: f64,
    is_closed: bool,
}

/// A point, and which way it goes from there. The way is one unit long.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heading {
    pub at: Point,
    pub way: Point,
}

impl Heading {
    /// The same place on the way back.
    pub(crate) fn back(self) -> Self {
        Self {
            way: self.way.map(|way| -way),
            ..self
        }
    }
}

/// Where one curve ends and the next one begins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joint {
    pub distance: f64,
    pub at: Point,
    /// How the first one arrives.
    pub before: Point,
    /// How the second one leaves.
    pub after: Point,
}

/// A piece of a curve that is short enough to be measured in one step.
#[derive(Clone, Debug, PartialEq)]
struct Span {
    curve: usize,
    ends: [End; 2],
    /// How far its end is from the start of the route.
    end: f64,
}

/// Where a part of a curve ends, and how fast the curve goes there.
#[derive(Clone, Copy, Debug, PartialEq)]
struct End {
    share: f64,
    speed: f64,
}

impl End {
    fn of(curve: &Curve, share: f64) -> Self {
        let speed = speed(curve, share);
        Self { share, speed }
    }
}

/// A curve is cut in two until that changes its length by less.
const EXACT: f64 = 1e-10;

/// It is cut so often at most. Only a curve that turns on the spot needs it.
const DEEPEST: u32 = 16;

/// A step of Newton's method leaves about the square of itself, so after one
/// that is less than this share of a span nothing is left that would count.
const CLOSE: f64 = 3e-5;

/// Distances are often a share of the whole length, and they round by less than
/// this share of it.
const ROUNDED: f64 = 1e-12;

impl Route {
    /// `None` if the contour goes nowhere.
    pub fn along(contour: &Contour) -> Option<Self> {
        let mut route = Self {
            curves: Vec::with_capacity(contour.curves.len()),
            ways: Vec::with_capacity(contour.curves.len()),
            spans: Vec::with_capacity(contour.curves.len()),
            rounded: 0.,
            is_closed: contour.is_closed,
        };
        for curve in &contour.curves {
            // One that is only a point has none, whatever rounding makes of its
            // length.
            let [Some(leaves), Some(arrives)] = [curve.way(0.), curve.way(1.)] else {
                continue;
            };
            let ends = [0., 1.].map(|share| End::of(curve, share));
            if curve.is_line() {
                route.push(ends, length(minus(curve.end(), curve.start())));
            } else {
                route.measure(curve, ends, integral(curve, ends), DEEPEST);
            }
            route.curves.push(*curve);
            route.ways.push([leaves, arrives]);
        }
        // The numbers of points round as well, and the more the larger they are.
        let points = route.curves.iter().flat_map(Curve::frame);
        let far = points.flatten().fold(0., |far: f64, at| far.max(at.abs()));
        route.rounded = (ROUNDED * route.length()).max(2. * f64::EPSILON * far);
        (!route.curves.is_empty()).then_some(route)
    }

    fn push(&mut self, ends: [End; 2], length: f64) {
        let end = self.length() + length;
        let curve = self.curves.len();
        self.spans.push(Span { curve, ends, end });
    }

    fn measure(&mut self, curve: &Curve, [from, to]: [End; 2], whole: f64, deeper: u32) {
        let middle = End::of(curve, (from.share + to.share) / 2.);
        let halves = [[from, middle], [middle, to]];
        let [first, second] = halves.map(|ends| integral(curve, ends));
        if deeper > 0 && (first + second - whole).abs() > EXACT * whole {
            self.measure(curve, halves[0], first, deeper - 1);
            self.measure(curve, halves[1], second, deeper - 1);
        } else {
            self.push(halves[0], first);
            self.push(halves[1], second);
        }
    }

    pub fn length(&self) -> f64 {
        self.spans.last().map_or(0., |span| span.end)
    }

    pub fn is_closed(&self) -> bool {
        self.is_closed
    }

    /// In how many steps it was measured.
    pub fn steps(&self) -> usize {
        self.spans.len()
    }

    /// Each curve with the distances of its ends.
    pub fn curves(&self) -> impl Iterator<Item = (&Curve, [f64; 2])> {
        let mut start = 0.;
        let spans = self.spans.chunk_by(|a, b| a.curve == b.curve);
        spans.map(move |spans| {
            let ends = [start, spans[spans.len() - 1].end];
            start = ends[1];
            (&self.curves[spans[0].curve], ends)
        })
    }

    /// The joints between its curves, and the one where a closed one begins.
    pub fn joints(&self) -> impl Iterator<Item = Joint> {
        let count = self.curves.len();
        let last = if self.is_closed { count } else { count - 1 };
        self.curves()
            .take(last)
            .enumerate()
            .map(move |(at, (curve, ends))| {
                let [[_, before], [after, _]] =
                    [at, (at + 1) % count].map(|curve| self.ways[curve]);
                Joint {
                    distance: ends[1],
                    at: curve.end(),
                    before,
                    after,
                }
            })
    }

    /// The point so far along it. On a joint the way is the one that the next
    /// curve takes. Nothing lies before the start or after the end.
    pub fn at(&self, distance: f64) -> Heading {
        let (span, share) = self.find(distance);
        let here = &self.spans[span];
        // It keeps its place next to a joint, and only turns.
        let next = self.spans.get(span + 1).filter(|next| {
            next.curve != here.curve && self.is_near(here.end, distance, [span, span + 1])
        });
        self.heading(here.curve, share, next.map(|next| self.ways[next.curve][0]))
    }

    /// The same point, and the way that leads there. On a joint that is the one
    /// of the curve before it.
    pub fn arriving(&self, distance: f64) -> Heading {
        let (span, share) = self.find(distance);
        let here = &self.spans[span];
        let before = span.checked_sub(1).filter(|&before| {
            let last = &self.spans[before];
            last.curve != here.curve && self.is_near(last.end, distance, [before, span])
        });
        let arrives = before.map(|before| self.ways[self.spans[before].curve][1]);
        self.heading(here.curve, share, arrives)
    }

    fn heading(&self, curve: usize, share: f64, way: Option<Point>) -> Heading {
        let ways = self.ways[curve];
        let curve = &self.curves[curve];
        // All that is left of a curve can be too short to have a way.
        let way = way.or_else(|| curve.way(share)).unwrap_or(ways[1]);
        Heading {
            at: curve.at(share),
            way,
        }
    }

    /// The curves from one distance to another.
    pub fn part(&self, from: f64, to: f64) -> Vec<Curve> {
        let [from, to] = [from, to].map(|distance| distance.clamp(0., self.length()));
        if from >= to {
            return Vec::new();
        }
        // A curve and a share of it. One that is next to an end is there.
        let place = |distance: f64| {
            let (number, share) = self.find(distance);
            let span = &self.spans[number];
            let [from, to] = span.ends.map(|end| end.share);
            let share = if self.is_near(span.end, distance, [number, number + 1]) {
                to
            } else if self.is_near(
                self.start(number),
                distance,
                [number.wrapping_sub(1), number],
            ) {
                from
            } else {
                share
            };
            (span.curve, share)
        };
        let [(first, leaves), (last, arrives)] = [place(from), place(to)];
        (first..=last)
            .filter_map(|at| {
                let from = if at == first { leaves } else { 0. };
                let to = if at == last { arrives } else { 1. };
                (from < to).then(|| self.curves[at].part(from, to))
            })
            .collect()
    }

    /// The span that holds a distance, and the share of its curve there.
    fn find(&self, distance: f64) -> (usize, f64) {
        let after = self.spans.partition_point(|span| span.end <= distance);
        let number = after.min(self.spans.len() - 1);
        let span = &self.spans[number];
        let start = self.start(number);
        let share = self.share(span, distance - start, span.end - start);
        (number, share)
    }

    /// How far the start of a span is from the start of the route.
    fn start(&self, span: usize) -> f64 {
        span.checked_sub(1)
            .map_or(0., |before| self.spans[before].end)
    }

    /// Whether a distance is meant to be where two spans meet. It isn't if one
    /// of them is so short that it could lie anywhere on it.
    fn is_near(&self, end: f64, distance: f64, spans: [usize; 2]) -> bool {
        let long = |span: usize| {
            let end = self.spans.get(span).map(|span| span.end);
            end.map_or(f64::INFINITY, |end| end - self.start(span))
        };
        let shortest = spans.map(long).into_iter().fold(f64::INFINITY, f64::min);
        (end - distance).abs() <= self.rounded.min(1e-5 * shortest)
    }

    /// The share of a curve that lies so far into a span.
    fn share(&self, span: &Span, distance: f64, length: f64) -> f64 {
        let [from, to] = span.ends.map(|end| end.share);
        if distance <= 0. {
            return from;
        }
        if distance >= length {
            return to;
        }
        let curve = &self.curves[span.curve];
        let done = distance / length;
        let even = from + (to - from) * done;
        if curve.is_line() {
            return even;
        }
        // The first guess goes as fast as the curve at both ends of the span.
        // That says nothing if it stands still there.
        let left = 1. - done;
        let [leaves, arrives] = span.ends.map(|end| length / end.speed);
        let guess = from
            + (to - from) * done * done * (3. - 2. * done)
            + done * left * (left * leaves - done * arrives);
        let mut share = if from < guess && guess < to {
            guess
        } else {
            even
        };
        // Newton's method, between two shares that the right one lies between.
        let [mut least, mut most] = [from, to];
        for _ in 0..24 {
            let here = End::of(curve, share);
            let off = integral(curve, [span.ends[0], here]) - distance;
            let next = share - off / here.speed;
            if (next - share).abs() <= CLOSE * (to - from) {
                return next.clamp(from, to);
            }
            if off > 0. {
                most = share;
            } else {
                least = share;
            }
            share = if least < next && next < most {
                next
            } else {
                (least + most) / 2.
            };
        }
        share
    }
}

fn speed(curve: &Curve, share: f64) -> f64 {
    let way = curve.speed(share);
    dot(way, way).sqrt()
}

/// The length of a part, by the rule of Lobatto with six points. The ends are
/// two of them, so a curve can't turn back beside one unnoticed.
fn integral(curve: &Curve, [from, to]: [End; 2]) -> f64 {
    let middle = (from.share + to.share) / 2.;
    let half = (to.share - from.share) / 2.;
    let pair = |off: f64| speed(curve, middle - half * off) + speed(curve, middle + half * off);
    let inner = 0.5548583770354864 * pair(0.2852315164806451);
    let outer = 0.378474956297847 * pair(0.7650553239294647);
    half * (inner + outer + (from.speed + to.speed) / 15.)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Bounds, Outline, Pen, Rule};
    use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};

    fn route(draw: impl FnOnce(&mut Pen)) -> Route {
        let mut pen = Pen::default();
        draw(&mut pen);
        let contours = Outline::Trace(pen.finish(Rule::NonZero)).contours();
        Route::along(&contours[0]).unwrap()
    }

    fn is_near(a: Point, b: Point, off: f64) -> bool {
        (0..2).all(|axis| (a[axis] - b[axis]).abs() <= off)
    }

    #[test]
    fn lengths_are_exact() {
        let circle = Outline::Ellipse(Bounds {
            min: [-3.; 2],
            max: [3.; 2],
        });
        let circle = Route::along(&circle.contours()[0]).unwrap();
        assert!((circle.length() - 6. * PI).abs() < 1e-9);
        for eighth in 0..16 {
            let angle = f64::from(eighth) * TAU / 16.;
            let (sine, cosine) = angle.sin_cos();
            let there = circle.at(angle * 3.);
            assert!(is_near(there.at, [3. * cosine, 3. * sine], 1e-9));
            assert!(is_near(there.way, [-sine, cosine], 1e-9));
        }
        // A parabola from 0 to 1 along y = x * x.
        let parabola = route(|pen| {
            pen.start([0., 0.]);
            pen.quad([0.5, 0.], [1., 1.]);
        });
        let known = 5_f64.sqrt() / 2. + (2. + 5_f64.sqrt()).ln() / 4.;
        assert!((parabola.length() - known).abs() < 1e-10);
    }

    #[test]
    fn a_curve_that_turns_on_the_spot_is_as_long_as_it_goes() {
        // Three quarters of the way there and back again.
        let there_and_back = route(|pen| {
            pen.start([0., 0.]);
            pen.quad([12., 0.], [6., 0.]);
        });
        assert!((there_and_back.length() - 10.).abs() < 1e-6);
        assert!(is_near(there_and_back.at(4.).way, [1., 0.], 1e-9));
        let back = there_and_back.at(9.);
        assert!(is_near(back.at, [7., 0.], 1e-6) && is_near(back.way, [-1., 0.], 1e-9));
        // Wherever on it that is.
        for bend in 1..200 {
            let bend = f64::from(bend) / 8.;
            let hook = Curve::conic([100., 0.], [bend, 0.], [50., 0.], 2.);
            let [least, most] = hook.reach([1., 0., 0.]);
            let hook = Route::along(&Contour {
                start: hook.start(),
                curves: vec![hook],
                is_closed: false,
            });
            let length = hook.unwrap().length();
            assert!(
                (length - (most - least) - (50. - least)).abs() < 1e-7,
                "{bend}"
            );
        }
    }

    #[test]
    fn what_only_a_rounding_moves_goes_nowhere() {
        let hair = 1e-13;
        let short = Curve::quad([5., 5.], [5. + hair, 5.], [5., 5. + hair]);
        let along = |curves| {
            Route::along(&Contour {
                start: [5., 5.],
                curves,
                is_closed: true,
            })
        };
        assert!(along(vec![short]).is_none());
        let long = Curve::line([5., 5.], [9., 5.]);
        let route = along(vec![short, long, short]).unwrap();
        assert_eq!(route.curves().count(), 1);
        for distance in [0., hair, 4., 5.] {
            assert!(is_near(route.at(distance).way, [1., 0.], 1e-12));
        }
        // One that stands still at its start goes somewhere right away.
        let slow = Curve::cubic([5., 5.], [5., 5.], [5., 5.], [5., 80.]);
        let route = along(vec![slow]).unwrap();
        for distance in [0., 1e-18, 1e-15, 1e-12, 1e-9, 1e-6] {
            assert!(is_near(route.at(distance).way, [0., 1.], 1e-12));
        }
    }

    #[test]
    fn a_joint_belongs_to_what_comes_after_it() {
        let corner = route(|pen| {
            pen.start([1., 1.]);
            pen.line([1., 1.]);
            pen.line([1.1, 1.]);
            pen.line([1.1, 1.3]);
        });
        let first = corner.at(0.);
        assert!(is_near(first.at, [1., 1.], 0.) && is_near(first.way, [1., 0.], 1e-12));
        let length = corner.length();
        // A quarter of the length is the corner, give or take a rounding.
        for off in [-1e-14, 0., 1e-14] {
            let there = corner.at(length * 0.25 + (0.1 - length * 0.25) * 0.99 + off);
            assert!(is_near(there.at, [1.1, 1.], 1e-3));
        }
        let joint: Vec<_> = corner.joints().collect();
        assert_eq!(joint.len(), 1);
        for off in [-1e-14, 0., 1e-14] {
            let there = corner.at(joint[0].distance + off);
            assert!(is_near(there.way, [0., 1.], 1e-12), "{off}");
            // The one before it still says what leads there.
            let there = corner.arriving(joint[0].distance + off);
            assert!(is_near(there.at, [1.1, 1.], 1e-6), "{off}");
            assert!(is_near(there.way, [1., 0.], 1e-12), "{off}");
        }
        let beyond = corner.arriving(joint[0].distance + 1e-6);
        assert!(is_near(beyond.way, [0., 1.], 1e-12));
        assert_eq!(corner.arriving(0.), first);
        // The end is no joint, so there it arrives.
        assert!(is_near(corner.at(length).way, [0., 1.], 1e-12));
        assert!(is_near(corner.at(length + 5.).at, [1.1, 1.3], 1e-6));
        // So it is far from zero, where points round more.
        let far = [0., 0.3].map(|off| 1_000_000. + off);
        let corner = Route::along(&Contour {
            start: [far[0], 0.],
            curves: vec![
                Curve::line([far[0], 0.], [far[1], 0.]),
                Curve::line([far[1], 0.], [far[1], 0.3]),
            ],
            is_closed: false,
        });
        let corner = corner.unwrap();
        assert!(corner.joints().next().unwrap().distance > 0.3 + 1e-11);
        assert!(is_near(corner.at(0.3).way, [0., 1.], 1e-12));
        assert!(is_near(corner.at(0.3 - 1e-8).way, [1., 0.], 1e-12));
    }

    #[test]
    fn a_part_ends_on_a_joint_and_not_next_to_it() {
        let square = route(|pen| {
            pen.start([0., 0.]);
            pen.line([0.3, 0.]);
            pen.line([0.3, 0.3]);
            pen.line([0., 0.3]);
            pen.close();
        });
        let length = square.length();
        assert!(square.is_closed());
        assert_eq!(square.joints().count(), 4);
        for off in [-1e-14, 0., 1e-14] {
            assert_eq!(square.part(0., length / 4. + off).len(), 1, "{off}");
            assert_eq!(square.part(length / 4. + off, length / 2. - off).len(), 1);
            assert_eq!(square.part(length / 4. + off, length).len(), 3, "{off}");
        }
        assert_eq!(square.part(length / 8., length * 5. / 8.).len(), 3);
        assert!(square.part(0.2, 0.2).is_empty() && square.part(0.3, 0.2).is_empty());
        assert_eq!(square.part(-1., length * 2.), square.curves);
    }

    #[test]
    fn the_parts_of_a_curve_are_as_long_as_they_say() {
        let curve = route(|pen| {
            pen.start([0., 0.]);
            pen.cubic([90., 10.], [-30., 60.], [70., 70.]);
            pen.conic([90., 90.], [20., 95.], FRAC_1_SQRT_2);
        });
        let length = curve.length();
        for [from, to] in [[0., 0.3], [0.1, 0.9], [0.65, 0.7]] {
            let part = Contour {
                start: [0.; 2],
                curves: curve.part(from * length, to * length),
                is_closed: false,
            };
            let part = Route::along(&part).unwrap();
            assert!((part.length() - (to - from) * length).abs() < 1e-7 * length);
            let [first, last] = [from, to].map(|share| curve.at(share * length).at);
            assert!(is_near(part.at(0.).at, first, 1e-9));
            assert!(is_near(part.at(length).at, last, 1e-9));
        }
    }
}
