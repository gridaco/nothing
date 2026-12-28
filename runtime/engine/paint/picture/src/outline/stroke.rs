//! What a line covers that has a width and runs along a contour.
//!
//! Picture a stretch as long as the line is wide. It stands across the contour
//! with its middle on it and moves along it. The line covers all that the
//! stretch passes, and what its corners and ends add.
mod leg;
mod side;

use super::{
    Contour, Curve, Heading, Outline, Pen, Rule, Trace,
    curve::{arc, back},
};
use crate::{
    Bounds,
    vector::{Point, away, length, minus},
};
use leg::{Leg, beside, legs};
use side::Side;
use std::f64::consts::{PI, SQRT_2, TAU};

/// How a line runs along a contour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub width: f64,
    pub cap: Cap,
    pub join: Join,
    /// How far the tip of a miter can be from the inside of its corner, in
    /// widths of the line. A longer one is cut off.
    pub limit: f64,
}

/// How a contour ends that isn't closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    Butt,
    Round,
    Square,
}

/// How the outside of a corner is filled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    Miter,
    /// Cut an overlong miter at the limit, perpendicular to its bisector.
    MiterClip,
    Round,
    Bevel,
}

/// The edge of a line strays by at most this share of half its width.
const FINE: f64 = 1. / 4096.;

impl Outline {
    /// What a line along this outline covers.
    pub fn stroked(&self, stroke: &Stroke) -> Self {
        let simple = match self {
            Self::Ellipse(bounds) => stroke.around_circle(bounds),
            Self::Box { bounds, radii } => stroke.around_box(bounds, radii),
            Self::Trace(_) => None,
        };
        simple.unwrap_or_else(|| Self::Trace(stroke.along(&self.contours())))
    }
}

impl Stroke {
    /// A larger circle, if the line covers the middle of this one.
    fn around_circle(&self, bounds: &Bounds) -> Option<Outline> {
        let [across, down] = bounds.sides();
        let is_full = across == down && across > 0. && self.width >= across;
        is_full.then(|| Outline::Ellipse(bounds.wider(self.width / 2.)))
    }

    /// A larger box, and a smaller one in it if the line doesn't cover the
    /// middle.
    fn around_box(&self, bounds: &Bounds, radii: &[Point; 4]) -> Option<Outline> {
        let half = self.width / 2.;
        let sides = bounds.sides();
        let sharp = match self.join {
            Join::Round => half,
            Join::Miter if self.limit >= SQRT_2 => 0.,
            _ => return None,
        };
        let is_round = radii.iter().all(|[across, down]| across == down);
        if !(half > 0. && sides[0].min(sides[1]) > 0. && is_round) {
            return None;
        }
        let corners = |radius: &dyn Fn(f64) -> f64| radii.map(|[corner, _]| [radius(corner); 2]);
        let outer = Outline::Box {
            bounds: bounds.wider(half),
            radii: corners(&|corner| if corner > 0. { corner + half } else { sharp }),
        };
        if sides[0].min(sides[1]) <= self.width {
            return Some(outer);
        }
        let inner = Outline::Box {
            bounds: bounds.wider(-half),
            radii: corners(&|corner| (corner - half).max(0.)),
        };
        let mut pen = Pen::default();
        pen.ring(&outer.contours()[0].curves);
        pen.ring(&back(&inner.contours()[0].curves));
        Some(Outline::Trace(pen.finish(Rule::NonZero)))
    }

    /// What a line along these contours covers.
    pub fn along(&self, contours: &[Contour]) -> Trace {
        let mut pen = Pen::default();
        if self.width > 0. {
            for contour in contours.iter().filter(|contour| contour.is_finite()) {
                self.widen(contour, &mut pen);
            }
        }
        pen.finish(Rule::NonZero)
    }

    pub(super) fn widen(&self, contour: &Contour, pen: &mut Pen) {
        let half = self.width / 2.;
        let points = || contour.curves.iter().flat_map(Curve::frame);
        let digits = contour.digits();
        let fine = (half * FINE).max(digits);
        // Where all is round it doesn't matter which way anything goes. Anywhere
        // else a way that is only a matter of rounding could be seen.
        let is_round = self.join == Join::Round && (self.cap == Cap::Round || contour.is_closed);
        // How far it gets from its start.
        let far = points().map(|at| length(minus(at, contour.start)));
        let far = far.fold(0., f64::max);
        if is_round && far > 0. && far <= digits.max(fine / 2.) {
            // Nobody can tell what it covers from a dot.
            let dot: Vec<Curve> = arc(contour.start, [half, 0.], -TAU).collect();
            return pen.ring(&dot);
        }
        let tidied;
        let curves = if is_round {
            &contour.curves
        } else {
            tidied = contour.tidied();
            &tidied.curves
        };
        // Each leg with how the corner before it is filled.
        let mut steps: Vec<(Leg, Join)> = Vec::new();
        for curve in curves {
            let mut join = self.join;
            for leg in legs(curve, half, fine) {
                steps.push((leg, join));
                // Within a curve all is round.
                join = Join::Round;
            }
        }
        let Some((&(first, join), &(last, _))) = steps.first().zip(steps.last()) else {
            // An isolated point has no direction. A move alone lifts the pen.
            if !contour.curves.is_empty() || contour.is_closed {
                self.dot(
                    Heading {
                        at: contour.start,
                        way: [1., 0.],
                    },
                    pen,
                );
            }
            return;
        };
        let [mut right, left] = [half, -half].map(|far| {
            let mut side = Side::new(far, fine, self.limit);
            let mut before = None;
            for (leg, join) in &steps {
                if let Some(before) = before {
                    side.join(before, leg, *join);
                }
                side.add(leg);
                before = Some(leg);
            }
            side.end(contour.is_closed.then_some((&last, &first, join)));
            side
        });
        // Every ring runs against the clock around what it adds, more or less.
        right.rings.iter().for_each(|ring| pen.ring(ring));
        left.rings.iter().for_each(|ring| pen.ring(&back(ring)));
        let left = back(&left.edge);
        if contour.is_closed {
            pen.ring(&right.edge);
            pen.ring(&left);
        } else {
            self.cap(last.end(), &mut right.edge);
            right.edge.extend(left);
            self.cap(first.start().back(), &mut right.edge);
            pen.ring(&right.edge);
        }
    }

    /// The two caps of a zero-length run. A dash retains the direction of
    /// its path even though it has no center line of its own.
    pub(super) fn dot(&self, end: Heading, pen: &mut Pen) {
        if self.cap == Cap::Butt {
            return;
        }
        let mut edge = Vec::new();
        self.cap(end, &mut edge);
        self.cap(end.back(), &mut edge);
        pen.ring(&edge);
    }

    /// Around an end, from the right of it to the left.
    fn cap(&self, end: Heading, edge: &mut Vec<Curve>) {
        let half = self.width / 2.;
        let [right, left] = [half, -half].map(|far| beside(end, far));
        match self.cap {
            Cap::Butt => edge.push(Curve::line(right, left)),
            Cap::Round => edge.extend(arc(end.at, minus(right, end.at), -PI)),
            Cap::Square => {
                let [far_right, far_left] = [right, left].map(|at| away(at, end.way, half));
                edge.push(Curve::line(right, far_right));
                edge.push(Curve::line(far_right, far_left));
                edge.push(Curve::line(far_left, left));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Point;
    use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2};

    fn trace(draw: impl FnOnce(&mut Pen)) -> Outline {
        let mut pen = Pen::default();
        draw(&mut pen);
        Outline::Trace(pen.finish(Rule::NonZero))
    }

    fn line(points: &[Point]) -> Outline {
        trace(|pen| {
            pen.start(points[0]);
            points[1..].iter().for_each(|&point| pen.line(point));
        })
    }

    fn plain(width: f64) -> Stroke {
        Stroke {
            width,
            cap: Cap::Butt,
            join: Join::Miter,
            limit: 4.,
        }
    }

    fn round(width: f64) -> Stroke {
        Stroke {
            cap: Cap::Round,
            join: Join::Round,
            ..plain(width)
        }
    }

    /// Whether an outline holds some points, and doesn't hold others.
    fn check(outline: &Outline, inside: &[Point], outside: &[Point]) {
        for &at in inside {
            assert!(outline.holds(at), "{at:?} is not in {outline:?}");
        }
        for &at in outside {
            assert!(!outline.holds(at), "{at:?} is in {outline:?}");
        }
    }

    #[test]
    fn an_end_is_filled_as_its_cap_says() {
        let along = line(&[[10., 10.], [20., 10.]]);
        let ended = |cap| along.stroked(&Stroke { cap, ..plain(4.) });
        let inside = [[10.01, 8.01], [19.99, 11.99]];
        let beyond = [[9.99, 10.], [20.01, 10.]];
        check(&ended(Cap::Butt), &inside, &beyond);
        // A round one ends two units on, and doesn't reach its corner.
        let corner = 2. * FRAC_1_SQRT_2;
        let near = [21.99, 10.];
        let far = [20.01 + corner, 10.01 + corner];
        check(&ended(Cap::Round), &[inside[0], beyond[0], near], &[far]);
        check(
            &ended(Cap::Square),
            &[near, far, [8.01, 8.01]],
            &[[22.01, 10.]],
        );
    }

    #[test]
    fn a_corner_is_filled_as_its_join_says() {
        let corner = line(&[[0., 0.], [20., 0.], [20., 20.]]);
        let joined = |join, limit| {
            let stroke = Stroke {
                join,
                limit,
                ..plain(4.)
            };
            corner.stroked(&stroke)
        };
        let tip = [21.99, -1.99];
        let round = [20. + 1.99 * FRAC_1_SQRT_2, -1.99 * FRAC_1_SQRT_2];
        let bevel = [20.99, -0.99];
        check(
            &joined(Join::Miter, 1.5),
            &[tip, round, bevel],
            &[[22.01, -1.]],
        );
        check(&joined(Join::Round, 1.5), &[round, bevel], &[tip]);
        check(&joined(Join::Bevel, 1.5), &[bevel], &[round, tip]);
        // The tip is the root of two widths away, so this one is cut off.
        check(&joined(Join::Miter, 1.4), &[bevel], &[round]);
        check(&joined(Join::MiterClip, 1.2), &[bevel, round], &[tip]);
        check(&joined(Join::MiterClip, 1.5), &[tip], &[]);
        // On the inside both sides end where they meet.
        let Outline::Trace(mitered) = joined(Join::Miter, 1.5) else {
            panic!("a line is no box");
        };
        assert_eq!(mitered.points().len(), 6);
        assert!(mitered.points().contains(&[18., 2.]));
    }

    #[test]
    fn a_line_that_goes_nowhere_is_a_dot() {
        let drawn = [
            (|pen: &mut Pen| pen.line([5., 5.])) as fn(&mut Pen),
            |pen| pen.close(),
            |pen| pen.cubic([5., 5.], [5., 5.], [5., 5.]),
        ];
        let dots = drawn.map(|draw| {
            trace(|pen| {
                pen.start([5., 5.]);
                draw(pen);
            })
        });
        let dots = dots.into_iter().chain([Outline::Box {
            bounds: Bounds {
                min: [5., 5.],
                max: [5., 5.],
            },
            radii: [[0.; 2]; 4],
        }]);
        for dot in dots {
            let ended = |cap| dot.stroked(&Stroke { cap, ..plain(4.) });
            let corner = [6.9, 6.9];
            check(&ended(Cap::Butt), &[], &[[5., 5.]]);
            check(
                &ended(Cap::Round),
                &[[5., 5.], [6.9, 5.], [5., 3.1]],
                &[corner],
            );
            check(&ended(Cap::Square), &[corner, [3.1, 3.1]], &[[7.1, 5.]]);
        }
        let lifted = trace(|pen| pen.start([5., 5.]));
        check(&lifted.stroked(&round(4.)), &[], &[[5., 5.]]);
    }

    #[test]
    fn a_closed_contour_has_no_ends() {
        let triangle = trace(|pen| {
            pen.start([0., 0.]);
            pen.line([40., 0.]);
            pen.line([20., 30.]);
            pen.close();
        });
        let drawn = triangle.stroked(&Stroke {
            limit: 10.,
            ..plain(4.)
        });
        // The first corner is as sharp as the others.
        check(
            &drawn,
            &[[-3., -1.9], [43., -1.9], [20., 1.9]],
            &[[20., 10.]],
        );
        assert_eq!(drawn.contours().len(), 2);
        assert_eq!(drawn.contours()[1].curves.len(), 3);
    }

    /// The least distance from a point to a contour.
    fn far(contours: &[Contour], at: Point) -> f64 {
        let curves = contours.iter().flat_map(|contour| &contour.curves);
        let steps = curves.flat_map(|curve| {
            (0..400).map(|step| {
                let [from, to] = [0, 1].map(|more| curve.at(f64::from(step + more) / 400.));
                let way = minus(to, from);
                let along = minus(at, from);
                let share = (way[0] * along[0] + way[1] * along[1])
                    / (way[0] * way[0] + way[1] * way[1]).max(f64::MIN_POSITIVE);
                length(minus(at, away(from, way, share.clamp(0., 1.))))
            })
        });
        steps.fold(f64::INFINITY, f64::min)
    }

    /// A round line covers what is nearer to its contour than half its width,
    /// however tight that bends.
    #[test]
    fn a_round_line_covers_all_that_is_near() {
        let shapes = [
            // A gentle bend, one with a turn both ways, a loop and a cusp.
            trace(|pen| {
                pen.start([10., 40.]);
                pen.quad([40., 0.], [70., 40.]);
            }),
            trace(|pen| {
                pen.start([10., 10.]);
                pen.cubic([80., 10.], [0., 70.], [70., 70.]);
            }),
            trace(|pen| {
                pen.start([20., 60.]);
                pen.cubic([110., 10.], [-30., 10.], [60., 60.]);
            }),
            trace(|pen| {
                pen.start([20., 20.]);
                pen.cubic([60., 60.], [20., 60.], [60., 20.]);
            }),
            // A bend that is nearly one, and a line that turns on the spot.
            trace(|pen| {
                pen.start([10., 40.]);
                pen.quad([75., 40.2], [20., 40.4]);
            }),
            trace(|pen| {
                pen.start([20., 40.]);
                pen.cubic([90., 40.], [-20., 40.], [60., 40.]);
            }),
            // A quarter of a circle, an ellipse, and a circle made of cubics.
            trace(|pen| {
                pen.start([50., 40.]);
                pen.conic([50., 50.], [40., 50.], FRAC_1_SQRT_2);
            }),
            Outline::Ellipse(Bounds {
                min: [15., 30.],
                max: [65., 50.],
            }),
            trace(|pen| {
                pen.start([50., 40.]);
                for quarter in 0..4 {
                    let turned = |x: f64, y: f64| {
                        let (sine, cosine) = (f64::from(quarter) * FRAC_PI_2).sin_cos();
                        [40. + x * cosine - y * sine, 40. + x * sine + y * cosine]
                    };
                    pen.cubic(turned(10., 5.5228), turned(5.5228, 10.), turned(0., 10.));
                }
            }),
            line(&[[20., 20.], [60., 20.], [21., 24.], [21., 60.], [22., 60.]]),
        ];
        for shape in &shapes {
            let contours = shape.contours();
            for width in [0.5, 6., 19., 60.] {
                let drawn = shape.stroked(&round(width));
                for row in 0..40 {
                    for column in 0..40 {
                        let at = [row, column].map(|at| f64::from(at) * 2.7 - 13.31);
                        let far = far(&contours, at) - width / 2.;
                        if far.abs() > 0.002 + width / 4000. {
                            let is_near = far < 0.;
                            assert_eq!(drawn.holds(at), is_near, "{at:?} {width} {shape:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_contour_with_a_point_that_is_nowhere_draws_nothing() {
        let drawn = trace(|pen| {
            pen.start([0., 0.]);
            pen.cubic([f64::NAN, 0.], [9., 9.], [20., 20.]);
            pen.start([0., 0.]);
            pen.line([20., 0.]);
        });
        check(&drawn.stroked(&round(4.)), &[[10., 0.]], &[[9., 9.]]);
    }

    #[test]
    fn a_turn_within_a_hair_is_round() {
        let half = 10.;
        for (long, turn) in [(10., 0.5_f64), (10., 1.5), (60., 0.5), (60., 1.5)] {
            let (sine, cosine) = turn.sin_cos();
            let ends = [[0., 0.], [long * cosine, -long * sine]];
            // These handles lie on one of its ends, but for a rounding.
            let near = [1e-7, 0.];
            for [from, to] in [ends, [ends[1], ends[0]]] {
                let hook = trace(|pen| {
                    pen.start(from);
                    pen.cubic(near, near, to);
                });
                // On the outside, halfway through the turn.
                let (sine, cosine) = (turn / 2.).sin_cos();
                let [inside, outside] =
                    [half - 0.01, half + 0.01].map(|far| [far * sine, far * cosine]);
                check(&hook.stroked(&plain(2. * half)), &[inside], &[outside]);
            }
        }
    }

    #[test]
    fn what_goes_around_within_a_hair_is_a_dot() {
        type Draw = fn(&mut Pen);
        let hairs: [(Point, Draw); 3] = [
            // The shortest of its sides is hardly more than a rounding.
            ([50., 0.], |pen| {
                pen.start([50.000008, -0.00004]);
                pen.line([50., 0.]);
                pen.line([49.999992, -0.000005]);
            }),
            // Only one of these has a way.
            ([0., 100.], |pen| {
                pen.start([-1.7e-10, 100.]);
                pen.conic([-1.7e-10, 100.], [-2.3e-10, 100.], 2.);
            }),
            // This one turns back twice.
            ([0., 0.], |pen| {
                pen.start([0., 0.]);
                pen.cubic([1e-8, 1e-8], [-3e-4, -2e-4], [0., 0.]);
            }),
        ];
        for ([x, y], draw) in hairs {
            let [alone, beside] = [false, true].map(|is_beside| {
                trace(|pen| {
                    draw(pen);
                    pen.close();
                    if is_beside {
                        pen.start([x, y]);
                        pen.line([x + 40., y]);
                    }
                })
            });
            for cap in [Cap::Round, Cap::Butt] {
                let [alone, beside] =
                    [&alone, &beside].map(|shape| shape.stroked(&Stroke { cap, ..round(20.) }));
                for step in 0..90 {
                    let (sine, cosine) = (f64::from(step) * TAU / 90.).sin_cos();
                    let [inside, outside] =
                        [9.99, 10.01].map(|far| [x + far * cosine, y + far * sine]);
                    check(&alone, &[inside], &[outside]);
                    check(&beside, &[inside], &[]);
                }
            }
        }
    }

    #[test]
    fn a_curve_that_nearly_stands_still_leaves_no_gap() {
        // It turns within a stretch that is too short to count.
        let slow = trace(|pen| {
            pen.start([-0.0009, 100.0024]);
            pen.cubic([50.0038, 99.9975], [0.0001, 99.9991], [50.0017, 100.0012]);
        });
        let line = slow.stroked(&round(100.));
        for step in 0..400 {
            let x = 24.9 + f64::from(step) * 0.0005;
            check(&line, &[[x, 96.], [x, 99.], [x, 101.], [x, 104.]], &[]);
        }
    }

    #[test]
    fn few_curves_are_enough() {
        let count = |outline: &Outline| -> usize {
            let contours = outline.contours();
            contours.iter().map(|contour| contour.curves.len()).sum()
        };
        let gentle = trace(|pen| {
            pen.start([0., 0.]);
            pen.quad([50., 50.], [100., 0.]);
        });
        let turned = trace(|pen| {
            pen.start([0., 0.]);
            pen.cubic([80., 0.], [20., 100.], [100., 100.]);
        });
        for width in [1., 10., 40.] {
            assert!(count(&gentle.stroked(&plain(width))) <= 10);
            assert!(count(&turned.stroked(&plain(width))) <= 18);
        }
        // What runs beside an arc of a circle is one, too.
        let ring = Outline::Ellipse(Bounds {
            min: [0., 0.],
            max: [100., 100.],
        });
        assert_eq!(count(&ring.stroked(&plain(10.))), 8);
        assert_eq!(
            ring.stroked(&plain(100.)),
            Outline::Ellipse(Bounds {
                min: [-50., -50.],
                max: [150., 150.],
            })
        );
    }

    #[test]
    fn a_stroke_around_a_box_is_one_box_in_another() {
        let boxed = |radius: f64| Outline::Box {
            bounds: Bounds {
                min: [10., 10.],
                max: [50., 30.],
            },
            radii: [[radius; 2]; 4],
        };
        let around = |radius, join, width| {
            let stroke = Stroke {
                join,
                ..plain(width)
            };
            boxed(radius).stroked(&stroke)
        };
        let ring = around(6., Join::Miter, 4.);
        let corner = [
            8. + 8. * (1. - FRAC_1_SQRT_2),
            8. + 8. * (1. - FRAC_1_SQRT_2),
        ];
        check(
            &ring,
            &[away(corner, [1., 1.], 0.01)],
            &[away(corner, [1., 1.], -0.01), [30., 20.]],
        );
        // As wide as the box is high, it leaves nothing open.
        let Outline::Box { bounds, radii } = around(6., Join::Miter, 20.) else {
            panic!("a full box is a box");
        };
        assert_eq!(
            (bounds.min, bounds.max, radii),
            ([0., 0.], [60., 40.], [[16.; 2]; 4])
        );
        let sharp = |join| match around(0., join, 20.) {
            Outline::Box { radii, .. } => Some(radii[0][0]),
            _ => None,
        };
        assert_eq!(
            [Join::Miter, Join::Round, Join::Bevel].map(sharp),
            [Some(0.), Some(10.), None]
        );
        check(&around(0., Join::Bevel, 20.), &[[5.5, 5.5]], &[[4.5, 4.5]]);
    }

    #[test]
    fn a_corner_within_a_curve_is_round_whatever_the_join() {
        // It turns back within less than the line is wide.
        let hook = trace(|pen| {
            pen.start([0., 0.]);
            pen.cubic([40., 0.], [40., 0.01], [0., 0.01]);
        });
        let drawn = hook.stroked(&plain(10.));
        let tip = 30.;
        check(
            &drawn,
            &[[tip + 4.9, 0.], [tip + 3.4, 3.4]],
            &[[tip + 5.1, 0.], [tip + 3.7, 3.7]],
        );
    }
}
