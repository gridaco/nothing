//! What is inside of an outline, exactly.
use super::{CORNERS, Curve, Outline, Rule};
use crate::{Bounds, Place, Point};

fn within(bounds: &Bounds, at: Point) -> bool {
    (0..2).all(|axis| bounds.min[axis] <= at[axis] && at[axis] < bounds.max[axis])
}

impl Outline {
    /// Tolerance in pixels when a crisp edge lies on a row of centers.
    pub const CRISP_TOLERANCE: f64 = 1e-6;

    /// Scan in the grid's axes. At a center on a boundary the span ending
    /// there owns the pixel. First choose the row's edges, then intersect
    /// them at the actual row center. A diagonal shift would stay on some
    /// edges and cross others in the wrong direction.
    pub(crate) fn covers_center(&self, [x, y]: Point, [dx, dy]: [Point; 2]) -> bool {
        let local = Place {
            across: [dx[0], dy[0], x],
            down: [dx[1], dy[1], y],
        };
        let grid = local.back().unwrap_or_else(|| Place::HERE.moved([-x, -y]));
        let mut turns = 0;
        self.any_curve(|curve| {
            turns += count::<true>(&curve.placed(&grid), [0.; 2]);
            false
        });
        match self.rule() {
            Rule::NonZero => turns != 0,
            Rule::EvenOdd => turns % 2 != 0,
        }
    }

    /// Whether a point is inside, in the outline's units.
    pub fn holds(&self, at: [f64; 2]) -> bool {
        match self {
            Self::Ellipse(bounds) => {
                let away = [0, 1].map(|axis| {
                    let [min, max] = [bounds.min, bounds.max].map(|end| end[axis]);
                    (at[axis] - (min + max) / 2.) / ((max - min) / 2.)
                });
                away[0] * away[0] + away[1] * away[1] < 1.
            }
            Self::Box { bounds, radii } => within(bounds, at) && !cut_off(bounds, radii, at),
            Self::Trace(trace) => {
                let mut turns = 0;
                self.any_curve(|curve| {
                    turns += crossings(curve, at);
                    false
                });
                match trace.rule() {
                    Rule::NonZero => turns != 0,
                    Rule::EvenOdd => turns % 2 != 0,
                }
            }
        }
    }
}

/// Whether a point in a box lies outside of its round corners.
fn cut_off(bounds: &Bounds, radii: &[Point; 4], at: Point) -> bool {
    CORNERS.into_iter().zip(radii).any(|(far, radius)| {
        // How far the point is from where the corner starts to turn, in radii.
        let past = [0, 1].map(|axis| {
            let radius = radius[axis];
            let from_edge = if far[axis] {
                bounds.max[axis] - at[axis]
            } else {
                at[axis] - bounds.min[axis]
            };
            (radius - from_edge) / radius
        });
        past.iter().all(|&past| past > 0.) && past[0] * past[0] + past[1] * past[1] > 1.
    })
}

/// How often a curve crosses the level line to the right of a point: down
/// minus up. All weights are above zero, so the curve stays between its
/// points.
pub(super) fn crossings(curve: &Curve, at: Point) -> i32 {
    count::<false>(curve, at)
}

fn count<const CRISP: bool>(curve: &Curve, at: Point) -> i32 {
    let before = |p: f64, axis: usize| {
        if CRISP {
            p < at[axis] - Outline::CRISP_TOLERANCE
        } else {
            p <= at[axis]
        }
    };
    // So deep only a hair is left.
    const DEEPEST: u32 = 48;
    if !curve.is_finite() {
        return 0;
    }
    let mut total = 0;
    let mut parts = vec![(*curve, 0)];
    while let Some((curve, depth)) = parts.pop() {
        let all = |test: &dyn Fn(Point) -> bool| curve.frame().all(test);
        if all(&|[_, y]| before(y, 1))
            || all(&|[_, y]| !before(y, 1))
            || all(&|[x, _]| before(x, 0))
        {
            continue;
        }
        let (first, last) = (curve.start(), curve.end());
        // Everything lies to the right, so only the ends count.
        let ends = i32::from(before(first[1], 1)) - i32::from(before(last[1], 1));
        if all(&|[x, _]| !before(x, 0)) || depth == DEEPEST {
            total += ends;
            continue;
        }
        if curve.is_line() {
            let share = (at[1] - first[1]) / (last[1] - first[1]);
            if !before(first[0] + (last[0] - first[0]) * share, 0) {
                total += ends;
            }
            continue;
        }
        parts.extend(curve.halves().map(|half| (half, depth + 1)));
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Trace, Verb};

    fn bounds(min: f64, max: f64) -> Bounds {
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
            let star = Trace::new(verbs, (0..5).map(corner).collect(), Vec::new(), rule);
            Outline::Trace(star.unwrap())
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
        let trace = Trace::new(verbs, points, Vec::new(), Rule::EvenOdd);
        let trace = Outline::Trace(trace.unwrap());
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
