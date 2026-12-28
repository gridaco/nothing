//! Exact point containment and coverage on a sampled grid.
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
    pub(crate) fn covers_center(&self, at: Point, pixel: [Point; 2]) -> bool {
        self.in_grid(at, pixel, true)
    }

    /// For a stored image, follow the chords used to draw each path.
    /// A single coverage position can be the only visible part of a mask.
    pub(crate) fn covers_sample(&self, at: Point, pixel: [Point; 2]) -> bool {
        match self {
            Self::Trace(_) => self.in_grid(at, pixel, false),
            _ => self.holds(at),
        }
    }

    /// Count the covered sample positions of a finished texel. Every
    /// position sees the same curve with the same steps in its own grid.
    pub(crate) fn covered_count(&self, place: &Place, at: [i32; 2]) -> Option<usize> {
        if !matches!(self, Self::Trace(_)) {
            return None;
        }
        let back = place.back()?;
        let mut grids = [Place::HERE; 64];
        for (grid, sample) in grids.iter_mut().zip(crate::Sample::finished(at)) {
            let [x, y] = back.at(sample.edges);
            let mut local = back;
            local.across[2] = x;
            local.down[2] = y;
            *grid = local.back()?;
        }
        let stray = Curve::tolerance(&grids[0]);
        let mut turns = [0i32; 64];
        self.any_curve(|curve| {
            let scan = Scan::Chords(curve.steps(stray));
            for (n, grid) in turns.iter_mut().zip(&grids) {
                *n += count(&curve.placed(grid), [0.; 2], scan);
            }
            false
        });
        let inside = |&n: &i32| match self.rule() {
            Rule::NonZero => n != 0,
            Rule::EvenOdd => n % 2 != 0,
        };
        Some(turns.into_iter().filter(inside).count())
    }

    fn in_grid(&self, [x, y]: Point, [dx, dy]: [Point; 2], crisp: bool) -> bool {
        let local = Place {
            across: [dx[0], dy[0], x],
            down: [dx[1], dy[1], y],
        };
        let grid = local.back().unwrap_or_else(|| Place::HERE.moved([-x, -y]));
        let stray = Curve::tolerance(&grid);
        let mut turns = 0;
        self.any_curve(|curve| {
            let scan = if crisp {
                Scan::Center
            } else {
                Scan::Chords(curve.steps(stray))
            };
            turns += count(&curve.placed(&grid), [0.; 2], scan);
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
    count(curve, at, Scan::Exact)
}

#[derive(Clone, Copy)]
enum Scan {
    Exact,
    Center,
    Chords(usize),
}

fn count(curve: &Curve, at: Point, scan: Scan) -> i32 {
    let before = |p: f64, axis: usize| match scan {
        Scan::Center => p < at[axis] - Outline::CRISP_TOLERANCE,
        _ => p <= at[axis],
    };
    // Use eight fractional bits for subpixel vertices. Finished coverage
    // points lie exactly on that grid, so rounding works relative to the
    // sample. The intersection along an edge keeps its full precision.
    let vertex = |p: Point| match scan {
        Scan::Chords(_) => p.map(|v| (v * 256.).round_ties_even() / 256.),
        _ => p,
    };
    // So deep only a hair is left.
    const DEEPEST: u32 = 48;
    if !curve.is_finite() {
        return 0;
    }
    let mut total = 0;
    let mut parts = Vec::new();
    let mut first_part = Some((*curve, 0, scan));
    while let Some((curve, depth, scan)) = first_part.take().or_else(|| parts.pop()) {
        // Test the control hull once. Most curves miss, leaving the stack empty.
        let mut all = [true; 4];
        for [x, y] in curve.frame().map(vertex) {
            let left = before(x, 0);
            let above = before(y, 1);
            all[0] &= above;
            all[1] &= !above;
            all[2] &= left;
            all[3] &= !left;
        }
        if all[0] || all[1] || all[2] {
            continue;
        }
        let [first, last] = [curve.start(), curve.end()].map(vertex);
        // Everything lies to the right, so only the ends count.
        let ends = i32::from(before(first[1], 1)) - i32::from(before(last[1], 1));
        if all[3] || depth == DEEPEST {
            total += ends;
            continue;
        }
        if curve.is_line() || matches!(scan, Scan::Chords(0 | 1)) {
            let share = (at[1] - first[1]) / (last[1] - first[1]);
            if !before(first[0] + (last[0] - first[0]) * share, 0) {
                total += ends;
            }
            continue;
        }
        // Divide at a vertex. This lets whole runs of chords miss the
        // scan line without generating all of their intermediate points.
        if let Scan::Chords(n) = scan {
            parts.extend(
                curve
                    .split_steps(n)
                    .map(|(part, n)| (part, depth + 1, Scan::Chords(n))),
            );
        } else {
            parts.extend(curve.halves().map(|half| (half, depth + 1, scan)));
        }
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
    fn an_exact_point_and_a_sample_can_see_different_sides_of_a_chord() {
        // The curve bends down by 0.01, less than one step's tolerance
        // at this scale. A finished coverage sample is just above it.
        let trace = Trace::new(
            vec![Verb::Move, Verb::Quad, Verb::Line, Verb::Line, Verb::Close],
            vec![[0., 0.], [0.5, 0.02], [1., 0.], [1., 1.], [0., 1.]],
            vec![],
            Rule::NonZero,
        )
        .unwrap();
        let outline = Outline::Trace(trace);
        let at = [38.5 / 64., 0.5 / 64.];
        assert!(!outline.holds(at));
        assert!(outline.covers_sample(at, [[1., 0.], [0., 1.]]));
        // Zooming in follows the bend more closely.
        assert!(!outline.covers_sample(at, [[0.125, 0.], [0., 0.125]]));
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
