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
    /// position sees the same chords. Subdivide them once where all
    /// samples agree on the rounded ends, otherwise query separately.
    pub(crate) fn covered_count(&self, place: &Place, at: [i32; 2]) -> Option<usize> {
        if !matches!(self, Self::Trace(_)) {
            return None;
        }
        // Use the same scale as in_grid. Very ill-conditioned transforms
        // can lose more than an outline digit in the round trip.
        let back = place.back()?;
        let place = back.back()?;
        let stretch = place.stretch();
        let error = stretch * back.stretch() * f64::EPSILON;
        if !error.is_finite() || error >= super::DIGITS * super::DIGITS {
            return None;
        }
        let stray = Curve::tolerance(&place);
        let mut turns = [0i32; 64];
        let uncertain = self.any_curve(|curve| {
            let placed = curve.placed(&place);
            !placed.is_finite() || !coverage(&placed, curve.steps(stray), at, &mut turns)
        });
        if uncertain {
            return None;
        }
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
            turns += count(&curve.placed(&grid), scan);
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

/// Wind one run of chords around the 64 sample positions of a pixel.
/// Return false if an end could round differently relative to a sample.
fn coverage(curve: &Curve, n: usize, at: [i32; 2], turns: &mut [i32; 64]) -> bool {
    let [x, y] = at.map(f64::from);
    let mut outside = [true; 4];
    for [u, v] in curve.frame() {
        outside[0] &= v <= y;
        outside[1] &= v >= y + 1.;
        outside[2] &= u <= x;
        outside[3] &= u >= x + 1.;
    }
    if outside[0] || outside[1] || outside[2] {
        return true;
    }
    if !outside[3] && n > 1 {
        return curve
            .split_steps(n)
            .into_iter()
            .all(|(part, steps)| coverage(&part, steps, at, turns));
    }
    // The sample positions are exactly representable in 256ths. Save
    // a digit of the outline's precision either side of each rounding tie.
    let mut ends = [curve.start(), curve.end()];
    for v in ends.as_flattened_mut() {
        let f = *v * 256.;
        let nearest = f.round_ties_even();
        if (f - nearest).abs() + super::DIGITS * f.abs().max(1.) >= 0.5 {
            return false;
        }
        *v = nearest / 256.;
    }
    let [[x1, y1], [x2, y2]] = ends;
    if y1 == y2 {
        return true;
    }
    let dx = x2 - x1;
    let dy = y2 - y1;
    for (w, sample) in turns.iter_mut().zip(crate::Sample::finished(at)) {
        let [u, v] = sample.edges;
        let winding = i32::from(y1 <= v) - i32::from(y2 <= v);
        if winding != 0 && (outside[3] || (x1 - u) + dx * ((v - y1) / dy) > 0.) {
            *w += winding;
        }
    }
    true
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
    count(curve, Scan::Exact(at))
}

#[derive(Clone, Copy)]
enum Scan {
    Exact(Point),
    Center,
    Chords(usize),
}

fn count(curve: &Curve, scan: Scan) -> i32 {
    if !curve.is_finite() {
        return 0;
    }
    // Exact and crisp queries can halve at most 48 times. A sampled
    // curve only splits its finite sequence of chords (at most 14 times).
    count_part(curve, scan, 48)
}

fn count_part(curve: &Curve, scan: Scan, left: u32) -> i32 {
    // Chord vertices are rounded to eight fractional bits relative to
    // the sample. Exactly half a unit rounds to zero, so testing the
    // unrounded controls against that boundary is sufficient.
    let before = |p: f64, axis: usize| match scan {
        Scan::Center => p < -Outline::CRISP_TOLERANCE,
        Scan::Chords(_) => p <= 1. / 512.,
        Scan::Exact(at) => p <= at[axis],
    };
    let mut all = [true; 4];
    for [x, y] in curve.frame() {
        let before_x = before(x, 0);
        let above = before(y, 1);
        all[0] &= above;
        all[1] &= !above;
        all[2] &= before_x;
        all[3] &= !before_x;
    }
    if all[0] || all[1] || all[2] {
        return 0;
    }
    if all[3] || left == 0 || curve.is_line() || matches!(scan, Scan::Chords(0 | 1)) {
        let first = curve.start();
        let last = curve.end();
        let ends = i32::from(before(first[1], 1)) - i32::from(before(last[1], 1));
        // Everything lies to the right, so only the ends count.
        if all[3] || left == 0 || ends == 0 {
            return ends;
        }
        // Only an actual crossing needs rounded ends. Keep the
        // intersection along this edge at full precision.
        let [first, last] = [first, last].map(|p| match scan {
            Scan::Chords(_) => p.map(|v| (v * 256.).round_ties_even() / 256.),
            _ => p,
        });
        let y = if let Scan::Exact(at) = scan {
            at[1]
        } else {
            0.
        };
        let share = (y - first[1]) / (last[1] - first[1]);
        let x = first[0] + (last[0] - first[0]) * share;
        let misses = match scan {
            Scan::Chords(_) => x <= 0.,
            _ => before(x, 0),
        };
        return if misses { 0 } else { ends };
    }
    // Divide at a vertex. Whole runs of chords can miss the scan line
    // without generating all of their intermediate points.
    if let Scan::Chords(n) = scan {
        let [(a, i), (b, j)] = curve.split_steps(n);
        count_part(&a, Scan::Chords(i), left - 1) + count_part(&b, Scan::Chords(j), left - 1)
    } else {
        let [a, b] = curve.halves();
        count_part(&a, scan, left - 1) + count_part(&b, scan, left - 1)
    }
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
    fn a_chord_near_a_rounding_tie_needs_individual_samples() {
        let mut path = crate::Pen::default();
        path.start([-0.375, 1.125]);
        path.cubic([0.5, -1.], [-0.75, 0.25], [1.125, 0.625]);
        path.line([0., 0.5]);
        path.close();
        let outline = Outline::Trace(path.finish(Rule::NonZero));
        let grid = Place::scaled([1.5; 2]).moved([1.5; 2]);
        assert_eq!(outline.covered_count(&grid, [1, 1]), None);
        let back = grid.back().unwrap();
        let count = crate::Sample::finished([1, 1])
            .filter(|s| outline.covers_sample(back.at(s.edges), s.pixel.map(|d| back.way(d))))
            .count();
        assert_eq!(count, 8);
    }

    #[test]
    fn a_half_unit_rounds_onto_the_sample_before_the_hull_test() {
        let half = 1.0_f64 / 512.;
        let crossing = |x, y| count(&Curve::line([x, y], [x, 1.]), Scan::Chords(1));
        assert_eq!(crossing(1., half), 1);
        assert_eq!(crossing(1., half.next_up()), 0);
        assert_eq!(crossing(half, -1.), 0);
        assert_eq!(crossing(half.next_up(), -1.), 1);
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
