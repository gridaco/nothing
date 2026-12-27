//! Curves as short straight lines.
use nothing_picture::{Bounds, Curve, Outline, Point, Rule, Trace, Verb, vector::length};
use std::f64::consts::{FRAC_PI_2, PI};

/// Chains of straight lines. A line closes each of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Chains {
    points: Vec<[f32; 2]>,
    /// Where each chain ends in `points`.
    ends: Vec<usize>,
    /// Lines outside of this only have to run around it as often.
    near: Option<Bounds>,
}

/// More lines than this for a round corner show nothing that fewer don't.
const MOST: f64 = 16_384.;

/// What is left out of a chain strays by so much of what a curve may.
const FINER: f64 = 1. / 16.;

/// Follow an outline so closely that no line strays farther from it than
/// `stray`, in the outline's units. An outline with a point that isn't a
/// finite number has no inside.
pub(super) fn flatten(outline: &Outline, stray: f64, near: Option<Bounds>) -> (Chains, Rule) {
    let mut chains = Chains {
        near,
        ..Chains::default()
    };
    let rule = match outline {
        Outline::Ellipse(bounds) => {
            let radii = bounds.sides().map(|side| side / 2.);
            chains.rounded(bounds.corners(), [radii; 4], stray);
            Rule::NonZero
        }
        Outline::Box { bounds, radii } => {
            chains.rounded(bounds.corners(), *radii, stray);
            Rule::NonZero
        }
        Outline::Trace(trace) => {
            chains.trace(trace, stray);
            trace.rule()
        }
    };
    let finite = chains.points.as_flattened().iter().all(|at| at.is_finite());
    let chains = if finite {
        chains.thinned(stray)
    } else {
        Chains::default()
    };
    (chains, rule)
}

impl Chains {
    /// About how much memory they take.
    pub(super) fn bytes(&self) -> usize {
        size_of_val(&*self.points) + size_of_val(&*self.ends)
    }

    /// The points of each chain.
    pub(super) fn iter(&self) -> impl Iterator<Item = &[[f32; 2]]> {
        let starts = [0].into_iter().chain(self.ends.iter().copied());
        let ends = starts.zip(&self.ends);
        ends.map(|(start, &end)| &self.points[start..end])
    }

    fn line(&mut self, to: Point) {
        if let [.., before, last] = self.points[self.start()..]
            && self.passes([before.map(f64::from), last.map(f64::from), to].into_iter())
        {
            // The way past what is near can be as short.
            self.points.pop();
        }
        self.points.push(to.map(|at| at as f32));
    }

    /// Where the last chain begins.
    fn start(&self) -> usize {
        self.ends.last().copied().unwrap_or_default()
    }

    fn end(&mut self) {
        if self.points.len() > self.start() {
            self.ends.push(self.points.len());
        }
    }

    /// The same chains, but with fewer points where a pixel shows many of them.
    /// The edge of a stroke has thousands if it is much larger in its own units
    /// than in the picture.
    fn thinned(self, stray: f64) -> Self {
        let is_dense = |points: &[[f32; 2]]| {
            let lines = points.windows(2);
            let long: f64 = lines.map(|ends| length(way(ends[0], ends[1]))).sum();
            points.len() > 3 && long < stray * points.len() as f64
        };
        if !self.iter().any(is_dense) {
            return self;
        }
        let mut chains = Self {
            near: self.near,
            ..Self::default()
        };
        for points in self.iter() {
            if is_dense(points) {
                thin(points, stray * FINER, &mut chains.points);
            } else {
                chains.points.extend(points);
            }
            chains.end();
        }
        chains
    }

    /// Whether nothing between some points comes near.
    fn passes(&self, points: impl Iterator<Item = Point>) -> bool {
        let Some(near) = self.near else {
            return false;
        };
        let mut around = Bounds::NOTHING;
        points.for_each(|point| around.meet(point));
        (0..2).any(|axis| around.max[axis] < near.min[axis] || around.min[axis] > near.max[axis])
    }

    /// Clockwise around a box from its top left corner. Each corner is a
    /// quarter of an ellipse.
    fn rounded(&mut self, corners: [Point; 4], radii: [Point; 4], stray: f64) {
        // Which way the middle of each quarter lies from its corner.
        const INWARD: [Point; 4] = [[1., 1.], [-1., 1.], [-1., -1.], [1., -1.]];
        for (quarter, (corner, radii)) in corners.into_iter().zip(radii).enumerate() {
            if radii.contains(&0.) {
                self.line(corner);
                continue;
            }
            let middle: Point =
                std::array::from_fn(|axis| corner[axis] + INWARD[quarter][axis] * radii[axis]);
            // A step of an angle strays `radius * (1 - cos(angle / 2))`.
            let slack = (stray / radii[0].max(radii[1])).min(1.);
            let steps = (FRAC_PI_2 / (2. * (1. - slack).acos()))
                .ceil()
                .clamp(1., MOST) as usize;
            for step in 0..=steps {
                let angle = PI + FRAC_PI_2 * (quarter as f64 + step as f64 / steps as f64);
                // The ends of a quarter lie exactly on the box.
                let (down, across) = match step {
                    0 => ([0., -1., 0., 1.][quarter], [-1., 0., 1., 0.][quarter]),
                    _ if step == steps => ([-1., 0., 1., 0.][quarter], [0., 1., 0., -1.][quarter]),
                    _ => angle.sin_cos(),
                };
                self.line([middle[0] + across * radii[0], middle[1] + down * radii[1]]);
            }
        }
        self.end();
    }

    fn trace(&mut self, trace: &Trace, stray: f64) {
        for (verb, curve) in trace.drawn() {
            match verb {
                Verb::Move => {
                    self.end();
                    self.line(curve.start());
                }
                Verb::Close => self.end(),
                _ => self.curve(&curve, stray),
            }
        }
        self.end();
    }

    fn curve(&mut self, curve: &Curve, stray: f64) {
        // It stays between the points of its frame.
        if !curve.is_line() && !self.passes(curve.frame()) {
            let steps = curve.steps(stray);
            for step in 1..steps {
                self.line(curve.at(step as f64 / steps as f64));
            }
        }
        self.line(curve.end());
    }
}

/// Pick points of a chain, so that the lines between them stray no farther than
/// `close` from the others.
fn thin(points: &[[f32; 2]], close: f64, picked: &mut Vec<[f32; 2]>) {
    let mut last = points[0];
    picked.push(last);
    let mut sight = Sight::default();
    for pair in points.windows(2) {
        if !sight.passes(way(last, pair[1]), close) {
            last = pair[0];
            picked.push(last);
            sight = Sight::default();
            sight.passes(way(last, pair[1]), close);
        }
    }
    picked.push(points[points.len() - 1]);
}

/// Which ways a line can go from a point so that it passes all that follow.
struct Sight {
    /// The way to the first of them that isn't right there.
    ahead: Option<Point>,
    /// The angles to both sides of it.
    between: [f64; 2],
    /// How far away the farthest of them is.
    far: f64,
}

impl Default for Sight {
    fn default() -> Self {
        Self {
            ahead: None,
            between: [-PI, PI],
            far: 0.,
        }
    }
}

impl Sight {
    /// Whether a line that goes this way ends no nearer than the points before
    /// and passes them so closely. It has to pass this end too from then on.
    fn passes(&mut self, to: Point, close: f64) -> bool {
        let far = length(to);
        if far <= close && self.ahead.is_none() {
            return true;
        }
        let [x, y] = *self.ahead.get_or_insert(to);
        let angle = (x * to[1] - y * to[0]).atan2(x * to[0] + y * to[1]);
        let [least, most] = self.between;
        let slack = (close / far).min(1.).asin();
        self.between = [least.max(angle - slack), most.min(angle + slack)];
        self.far = self.far.max(far);
        (least..=most).contains(&angle) && far + close >= self.far
    }
}

fn way(from: [f32; 2], to: [f32; 2]) -> Point {
    [0, 1].map(|axis| f64::from(to[axis]) - f64::from(from[axis]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chains(outline: &Outline, stray: f64) -> Vec<Vec<[f32; 2]>> {
        chains_near(outline, stray, None)
    }

    fn chains_near(outline: &Outline, stray: f64, near: Option<Bounds>) -> Vec<Vec<[f32; 2]>> {
        let (chains, _) = flatten(outline, stray, near);
        chains.iter().map(<[_]>::to_vec).collect()
    }

    /// The farthest that the middle of a line lies from a circle around zero.
    fn strays_from_circle(points: &[[f32; 2]], radius: f64) -> f64 {
        let middles = points.windows(2).map(|pair| {
            let [x, y] = [0, 1].map(|axis| f64::from(pair[0][axis] + pair[1][axis]) / 2.);
            (x.hypot(y) - radius).abs()
        });
        middles.fold(0., f64::max)
    }

    #[test]
    fn a_circle_is_followed_as_closely_as_asked() {
        let circle = Outline::Ellipse(Bounds {
            min: [-50.; 2],
            max: [50.; 2],
        });
        for stray in [1., 0.1, 0.01] {
            let round = &chains(&circle, stray)[0];
            assert!(strays_from_circle(round, 50.) <= stray * 1.001);
            // A quarter of the lines would stray sixteen times as far.
            assert!(strays_from_circle(round, 50.) > stray / 8.);
        }
        let round = &chains(&circle, 0.1)[0];
        for corner in [[-50., 0.], [0., -50.], [50., 0.], [0., 50.]] {
            assert!(round.contains(&corner), "{corner:?}");
        }
    }

    #[test]
    fn every_curve_is_followed_as_closely_as_asked() {
        use Verb::*;
        let half = std::f32::consts::FRAC_1_SQRT_2;
        // A quarter of a circle, exactly and nearly.
        let conic = Trace::new(
            vec![Move, Conic],
            vec![[50., 0.], [50., 50.], [0., 50.]],
            vec![half],
            Rule::NonZero,
        );
        let kappa = 50. * 0.552_284_8;
        let cubic = Trace::new(
            vec![Move, Cubic],
            vec![[50., 0.], [50., kappa], [kappa, 50.], [0., 50.]],
            Vec::new(),
            Rule::NonZero,
        );
        for (trace, off) in [(conic, 0.), (cubic, 0.014)] {
            let outline = Outline::Trace(trace.unwrap());
            for stray in [1., 0.1, 0.02] {
                let round = &chains(&outline, stray)[0];
                assert!(strays_from_circle(round, 50.) <= stray + off, "{stray}");
                assert!(round.len() < 60, "{} lines", round.len());
            }
        }
        // Halfway along this parabola the control point pulls it 5 down.
        let quad = Trace::new(
            vec![Move, Quad],
            vec![[0., 0.], [10., 10.], [20., 0.]],
            Vec::new(),
            Rule::NonZero,
        );
        let quad = &chains(&Outline::Trace(quad.unwrap()), 0.01)[0];
        let lowest = quad.iter().map(|at| at[1]).fold(0., f32::max);
        assert!((lowest - 5.).abs() < 0.02, "{lowest}");
    }

    #[test]
    fn a_curve_is_followed_only_where_it_comes_near() {
        let circle = Outline::Ellipse(Bounds {
            min: [-1000.; 2],
            max: [1000.; 2],
        });
        // A part of its right edge.
        let is_near = |at: &&[f32; 2]| at[0] >= 950. && at[1].abs() <= 50.;
        let near = Bounds {
            min: [950., -50.],
            max: [1050., 50.],
        };
        let whole = &chains(&circle, 0.01)[0];
        let part = &chains_near(&circle, 0.01, Some(near))[0];
        let seen: Vec<_> = whole.iter().filter(is_near).collect();
        assert!(seen.len() > 10 && part.iter().filter(is_near).eq(seen.iter().copied()));
        assert!(part.len() < seen.len() + 8 && part.len() * 8 < whole.len());
    }

    /// A coast with many bays, a few lines that go there and back, and far more
    /// points than anybody can see.
    #[test]
    fn many_points_in_a_pixel_become_few() {
        let count = 200_000;
        let coast = (0..count).map(|number| {
            let angle = f64::from(number) / f64::from(count) * 2. * PI;
            let spike = if number % 50_000 < 40 { 3. } else { 0. };
            let radius = 20. + (angle * 9.).sin() + spike;
            [radius * angle.cos(), radius * angle.sin()].map(|at| at as f32)
        });
        let coast: Vec<_> = coast.collect();
        let mut verbs = vec![Verb::Move];
        verbs.resize(coast.len(), Verb::Line);
        let trace = Trace::new(verbs, coast.clone(), Vec::new(), Rule::NonZero).unwrap();
        let outline = Outline::Trace(trace);
        let stray = 1. / 64.;
        let few = &chains(&outline, stray)[0];
        assert!(few.len() < 1500, "{} points", few.len());
        assert_eq!(
            [few[0], few[few.len() - 1]],
            [coast[0], coast[coast.len() - 1]]
        );
        let mut lines = few.windows(2);
        let mut line = lines.next().unwrap();
        for &at in &coast {
            // Every point lies on the line that takes its place.
            while at == line[1]
                && let Some(next) = lines.next()
            {
                line = next;
            }
            let [along, to] = [way(line[0], line[1]), way(line[0], at)];
            let far = length(along);
            let share = ((to[0] * along[0] + to[1] * along[1]) / (far * far)).clamp(0., 1.);
            let off = [0, 1].map(|axis| to[axis] - share * along[axis]);
            assert!(
                length(off) < 1.5 * FINER * stray,
                "{at:?} is off by {off:?}"
            );
        }
        // Fewer points are all needed.
        let seen = 1. / 8192.;
        assert_eq!(chains(&outline, seen)[0], coast);
    }

    #[test]
    fn a_contour_ends_where_the_next_one_starts() {
        use Verb::*;
        let trace = Trace::new(
            vec![Move, Line, Line, Close, Move, Move, Line, Line],
            vec![
                [0., 0.],
                [4., 0.],
                [0., 4.],
                [9., 9.],
                [5., 5.],
                [6., 5.],
                [5., 6.],
            ],
            Vec::new(),
            Rule::EvenOdd,
        );
        let lengths = chains(&Outline::Trace(trace.unwrap()), 0.1);
        assert_eq!(lengths.iter().map(Vec::len).collect::<Vec<_>>(), [3, 1, 3]);
    }

    #[test]
    fn an_outline_without_finite_points_has_no_inside() {
        let edge = |far| {
            Outline::Ellipse(Bounds {
                min: [0.; 2],
                max: [far, 1.],
            })
        };
        assert!(!chains(&edge(1.), 0.1).is_empty());
        assert!(chains(&edge(f64::INFINITY), 0.1).is_empty());
        assert!(chains(&edge(f64::NAN), 0.1).is_empty());
    }
}
