//! What is inside of an outline, exactly.
use super::Point;
use crate::{Bounds, Outline, Rule, Trace, Verb};

fn within(bounds: &Bounds, at: Point) -> bool {
    (0..2).all(|axis| {
        f64::from(bounds.min[axis]) <= at[axis] && at[axis] < f64::from(bounds.max[axis])
    })
}

/// Points of a curve, each with its weight and multiplied by it.
pub(crate) type Curve<'a> = &'a [[f64; 3]];

impl Outline {
    /// Whether a point is inside, in the outline's units.
    pub fn holds(&self, at: [f64; 2]) -> bool {
        match self {
            Self::Ellipse(bounds) => {
                let away = [0, 1].map(|axis| {
                    let [min, max] = [bounds.min, bounds.max].map(|end| f64::from(end[axis]));
                    (at[axis] - (min + max) / 2.) / ((max - min) / 2.)
                });
                away[0] * away[0] + away[1] * away[1] < 1.
            }
            Self::Box { bounds, radii } => within(bounds, at) && !cut_off(bounds, radii, at),
            Self::Trace(trace) => trace.holds(at),
        }
    }

    /// Whether a curve of its edge is what is looked for.
    pub(crate) fn any_curve(&self, mut is: impl FnMut(Curve<'_>) -> bool) -> bool {
        match self {
            Self::Ellipse(bounds) => {
                let radii = [0, 1].map(|axis| (bounds.max[axis] - bounds.min[axis]) / 2.);
                round_box(bounds, &[radii; 4]).any(|curve| is(&curve))
            }
            Self::Box { bounds, radii } => round_box(bounds, radii).any(|curve| is(&curve)),
            Self::Trace(trace) => trace.any_curve(is),
        }
    }
}

/// The corners of a box, one after the other around it: which of them lie at
/// its far end, across and down.
const CORNERS: [[bool; 2]; 4] = [[false, false], [true, false], [true, true], [false, true]];

/// The edge of a box, side by side and corner by corner.
fn round_box(bounds: &Bounds, radii: &[[f32; 2]; 4]) -> impl Iterator<Item = Vec<[f64; 3]>> {
    // Where a corner starts to turn on the side along each axis, and the
    // corner itself.
    let corner = |number: usize| {
        let far = CORNERS[number];
        let corner = [0, 1].map(|axis| {
            let ends = [bounds.min, bounds.max][usize::from(far[axis])];
            f64::from(ends[axis])
        });
        let from = |axis: usize| {
            let radius = f64::from(radii[number][axis]);
            let mut from = corner;
            from[axis] += if far[axis] { -radius } else { radius };
            from
        };
        ([from(0), from(1)], corner)
    };
    let corners = [0, 1, 2, 3].map(corner);
    (0..4).flat_map(move |number| {
        let (ends, corner) = corners[number];
        let weight = std::f64::consts::FRAC_1_SQRT_2;
        let [x, y] = corner.map(|n| n * weight);
        let turn = vec![plain(ends[0]), [x, y, weight], plain(ends[1])];
        // The first and the third side run across.
        let axis = number % 2;
        let (next, _) = corners[(number + 1) % 4];
        [turn, vec![plain(ends[axis]), plain(next[axis])]]
    })
}

/// Whether a point in a box lies outside of its round corners.
fn cut_off(bounds: &Bounds, radii: &[[f32; 2]; 4], at: Point) -> bool {
    CORNERS.into_iter().zip(radii).any(|(far, radius)| {
        // How far the point is from where the corner starts to turn, in radii.
        let past = [0, 1].map(|axis| {
            let radius = f64::from(radius[axis]);
            let from_edge = if far[axis] {
                f64::from(bounds.max[axis]) - at[axis]
            } else {
                at[axis] - f64::from(bounds.min[axis])
            };
            (radius - from_edge) / radius
        });
        past.iter().all(|&past| past > 0.) && past[0] * past[0] + past[1] * past[1] > 1.
    })
}

impl Trace {
    fn holds(&self, at: Point) -> bool {
        let mut turns = 0;
        self.any_curve(|curve| {
            turns += crossings(curve, at);
            false
        });
        match self.rule() {
            Rule::NonZero => turns != 0,
            Rule::EvenOdd => turns % 2 != 0,
        }
    }

    /// Whether a curve of its edge is what is looked for. A line closes every
    /// part of it.
    pub(super) fn any_curve(&self, mut is: impl FnMut(Curve<'_>) -> bool) -> bool {
        let mut points = self.points().iter().map(|point| point.map(f64::from));
        let mut weights = self.weights().iter().map(|&weight| f64::from(weight));
        let mut next = || points.next().unwrap_or_default();
        let [mut start, mut here] = [[0.; 2]; 2];
        // Nothing is left to close where a part ends at its start.
        let closes = |here, start, is: &mut dyn FnMut(Curve<'_>) -> bool| {
            here != start && is(&[plain(here), plain(start)])
        };
        for verb in self.verbs() {
            let curve: Curve<'_> = match verb {
                Verb::Move => {
                    if closes(here, start, &mut is) {
                        return true;
                    }
                    start = next();
                    here = start;
                    continue;
                }
                Verb::Close => &[plain(here), plain(start)],
                Verb::Line => &[plain(here), plain(next())],
                Verb::Quad => &[plain(here), plain(next()), plain(next())],
                Verb::Conic => {
                    let ([x, y], weight) = (next(), weights.next().unwrap_or(1.));
                    &[plain(here), [x * weight, y * weight, weight], plain(next())]
                }
                Verb::Cubic => &[plain(here), plain(next()), plain(next()), plain(next())],
            };
            if is(curve) {
                return true;
            }
            if let Some([x, y, _]) = curve.last() {
                here = [*x, *y];
            }
        }
        closes(here, start, &mut is)
    }
}

pub(super) fn plain([x, y]: Point) -> [f64; 3] {
    [x, y, 1.]
}

/// How often a curve crosses the level line to the right of a point: down
/// minus up. All weights are above zero, so the curve stays between its
/// points.
fn crossings(curve: &[[f64; 3]], at: Point) -> i32 {
    // So deep only a hair is left.
    const DEEPEST: u32 = 48;
    let mut total = 0;
    let mut parts = vec![(curve.to_vec(), 0)];
    while let Some((curve, depth)) = parts.pop() {
        let place = |[x, y, weight]: &[f64; 3]| [x / weight, y / weight];
        let all = |test: &dyn Fn(Point) -> bool| curve.iter().map(place).all(test);
        let (first, last) = (place(&curve[0]), place(&curve[curve.len() - 1]));
        if all(&|[_, y]| y <= at[1]) || all(&|[_, y]| y > at[1]) || all(&|[x, _]| x <= at[0]) {
            continue;
        }
        // Everything lies to the right, so only the ends count.
        let ends = i32::from(first[1] <= at[1]) - i32::from(last[1] <= at[1]);
        if all(&|[x, _]| x > at[0]) || depth == DEEPEST {
            total += ends;
            continue;
        }
        if curve.len() == 2 {
            let share = (at[1] - first[1]) / (last[1] - first[1]);
            if first[0] + (last[0] - first[0]) * share > at[0] {
                total += ends;
            }
            continue;
        }
        let (left, right) = halves(curve);
        parts.push((left, depth + 1));
        parts.push((right, depth + 1));
    }
    total
}

/// Split a curve in the middle.
pub(super) fn halves(mut curve: Vec<[f64; 3]>) -> (Vec<[f64; 3]>, Vec<[f64; 3]>) {
    let mut left = vec![curve[0]];
    let mut right = vec![curve[curve.len() - 1]];
    while curve.len() > 1 {
        curve = (curve.windows(2))
            .map(|pair| [0, 1, 2].map(|n| (pair[0][n] + pair[1][n]) / 2.))
            .collect();
        left.push(curve[0]);
        right.push(curve[curve.len() - 1]);
    }
    right.reverse();
    (left, right)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(min: f32, max: f32) -> Bounds {
        Bounds {
            min: [min; 2],
            max: [max; 2],
        }
    }

    #[test]
    fn round_outlines_are_exact() {
        // The same circle as an ellipse, as a box with round corners and as
        // four arcs.
        let ellipse = Outline::Ellipse(bounds(-10., 10.));
        let round = Outline::Box {
            bounds: bounds(-10., 10.),
            radii: [[10.; 2]; 4],
        };
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let trace = Trace::new(
            [vec![Verb::Move], vec![Verb::Conic; 4], vec![Verb::Close]].concat(),
            vec![
                [10., 0.],
                [10., 10.],
                [0., 10.],
                [-10., 10.],
                [-10., 0.],
                [-10., -10.],
                [0., -10.],
                [10., -10.],
                [10., 0.],
            ],
            vec![half; 4],
            Rule::NonZero,
        );
        let trace = Outline::Trace(trace.unwrap());
        for step in 0..360 {
            let (sine, cosine) = f64::from(step).to_radians().sin_cos();
            for (radius, inside) in [(9.9999, true), (10.0001, false), (3., true)] {
                let at = [cosine * radius, sine * radius];
                for outline in [&ellipse, &round, &trace] {
                    assert_eq!(outline.holds(at), inside, "{at:?} {outline:?}");
                }
            }
        }
    }

    #[test]
    fn the_rule_says_what_is_inside_a_star() {
        let star = |rule| {
            let corner = |n: usize| {
                let angle = n as f32 * 0.8 * std::f32::consts::PI;
                [angle.sin() * 10., -angle.cos() * 10.]
            };
            let verbs = [vec![Verb::Move], vec![Verb::Line; 4], vec![Verb::Close]].concat();
            Trace::new(verbs, (0..5).map(corner).collect(), Vec::new(), rule).unwrap()
        };
        let [full, hollow] = [Rule::NonZero, Rule::EvenOdd].map(star);
        assert!(full.holds([0., 0.]) && !hollow.holds([0., 0.]));
        assert!(full.holds([0., -9.]) && hollow.holds([0., -9.]));
        assert!(!full.holds([0., 9.]) && !hollow.holds([0., 9.]));
    }

    #[test]
    fn a_cubic_can_cross_a_line_three_times() {
        let verbs = vec![Verb::Move, Verb::Cubic, Verb::Line, Verb::Line];
        let points = vec![
            [0., 0.],
            [1., 30.],
            [2., -20.],
            [3., 10.],
            [9., 10.],
            [9., 0.],
        ];
        let trace = Trace::new(verbs, points, Vec::new(), Rule::EvenOdd).unwrap();
        // The curve's height over its x, worked out apart.
        let height = |x: f64| {
            let t = x / 3.;
            90. * t * (1. - t) * (1. - t) - 60. * t * t * (1. - t) + 10. * t * t * t
        };
        for x in 1..60 {
            let x = f64::from(x) / 20.;
            for y in -100..200 {
                let y = f64::from(y) / 20. + 0.013;
                let between = (0. ..height(x)).contains(&y) || (height(x)..0.).contains(&y);
                assert_eq!(trace.holds([x, y]), between, "{x} {y}");
            }
        }
    }
}
