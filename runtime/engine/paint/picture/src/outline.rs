//! Where the edge of a shape runs.

mod curve;
mod dash;
mod inside;
mod merge;
mod pen;
mod route;
mod stroke;

use crate::{
    Bounds, Place,
    vector::{Point, length, minus},
};
pub use curve::Curve;
pub use merge::Merge;
pub use pen::Pen;
pub use route::{Heading, Joint, Route};
pub use stroke::{Cap, Join, Stroke};

/// The edge of a shape, in the shape's units. The ellipse and the corners
/// are exact, not made of short lines.
#[derive(Clone, Debug, PartialEq)]
pub enum Outline {
    /// It begins at its rightmost point and runs clockwise.
    Ellipse(Bounds),
    /// A box. It begins where its top left corner ends and runs clockwise. Each
    /// corner is a quarter of an ellipse, with a radius across and one down,
    /// clockwise from the top left. Zeros leave the corner sharp.
    Box {
        bounds: Bounds,
        radii: [Point; 4],
    },
    Trace(Trace),
}

/// Lines and curves that go on from each other.
#[derive(Clone, Debug, PartialEq)]
pub struct Contour {
    pub start: Point,
    /// A line back to the start is one of them if the contour is closed and
    /// ends somewhere else.
    pub curves: Vec<Curve>,
    /// Whether it says so. It is filled as if a line closed it anyway.
    pub is_closed: bool,
}

/// Points of an outline have about seven digits. Nothing is finer than this
/// share of the farthest one.
const DIGITS: f64 = 1. / 4_194_304.;

impl Contour {
    /// Curves that go on from each other. A line closes them if they are to be
    /// closed and end somewhere else. `None` if there are none.
    pub fn new(mut curves: Vec<Curve>, is_closed: bool) -> Option<Self> {
        let start = curves.first()?.start();
        let end = curves.last()?.end();
        if is_closed && end != start {
            curves.push(Curve::line(end, start));
        }
        Some(Self {
            start,
            curves,
            is_closed,
        })
    }

    /// Whether it stays at its start, so that it has no way and no length.
    pub fn is_point(&self) -> bool {
        self.curves.iter().all(|curve| curve.way(0.).is_none())
    }

    /// The same in the units of what holds the thing that it belongs to.
    pub fn placed(&self, place: &Place) -> Self {
        Self {
            start: place.at(self.start),
            curves: (self.curves.iter().map(|curve| curve.placed(place))).collect(),
            is_closed: self.is_closed,
        }
    }

    /// The same without curves so short that which way they go is only a matter
    /// of rounding.
    pub fn tidied(&self) -> Self {
        let digits = self.digits();
        let mut here = self.start;
        let mut curves = Vec::with_capacity(self.curves.len());
        for curve in &self.curves {
            if curve.frame().all(|at| length(minus(at, here)) <= digits) {
                continue;
            }
            curves.push(if curve.is_line() {
                Curve::line(here, curve.end())
            } else {
                *curve
            });
            here = curve.end();
        }
        Self { curves, ..*self }
    }

    /// The least that its points can tell apart.
    fn digits(&self) -> f64 {
        let points = self.curves.iter().flat_map(Curve::frame);
        DIGITS * points.flatten().fold(0., |far: f64, at| far.max(at.abs()))
    }

    /// Whether it is anywhere.
    fn is_finite(&self) -> bool {
        self.curves.iter().all(Curve::is_finite)
    }
}

impl Default for Outline {
    /// Nothing is drawn.
    fn default() -> Self {
        Self::Trace(Pen::default().finish(Rule::NonZero))
    }
}

impl From<Bounds> for Outline {
    /// A box with sharp corners.
    fn from(bounds: Bounds) -> Self {
        Self::Box {
            bounds,
            radii: [[0.; 2]; 4],
        }
    }
}

impl Outline {
    /// Whether nothing is drawn, not even a point.
    pub fn is_empty(&self) -> bool {
        matches!(self, Self::Trace(trace) if trace.verbs.is_empty())
    }

    /// Whether every number of it fits into a picture.
    pub fn is_finite(&self) -> bool {
        let fit = |points: &[Point]| {
            let mut numbers = points.as_flattened().iter();
            numbers.all(|n| (*n as f32).is_finite())
        };
        match self {
            Self::Ellipse(bounds) => fit(&[bounds.min, bounds.max]),
            Self::Box { bounds, radii } => fit(&[bounds.min, bounds.max]) && fit(radii),
            Self::Trace(trace) => {
                let mut numbers = trace.points.as_flattened().iter().chain(&trace.weights);
                numbers.all(|n| n.is_finite())
            }
        }
    }

    /// How much memory it takes.
    pub fn bytes(&self) -> usize {
        size_of::<Self>()
            + match self {
                Self::Ellipse(_) | Self::Box { .. } => 0,
                Self::Trace(trace) => {
                    size_of_val(trace.verbs())
                        + size_of_val(trace.points())
                        + size_of_val(trace.weights())
                        + trace.hull.as_deref().map_or(0, size_of_val)
                }
            }
    }

    /// The same outline in the units of what holds it. It begins at the same
    /// point and goes the same way.
    pub fn placed(&self, place: &Place) -> Self {
        let [a, b, _] = place.across;
        let [d, e, _] = place.down;
        let is_scaled = b == 0. && d == 0. && a > 0. && e > 0.;
        match self {
            Self::Ellipse(bounds) if is_scaled => Self::Ellipse(place.around(bounds)),
            Self::Box { bounds, radii } if is_scaled => Self::Box {
                bounds: place.around(bounds),
                radii: radii.map(|[across, down]| [a * across, e * down]),
            },
            Self::Ellipse(_) | Self::Box { .. } => {
                let mut pen = Pen::default();
                for contour in self.contours() {
                    pen.start(place.at(contour.start));
                    for curve in &contour.curves {
                        pen.curve(&curve.placed(place));
                    }
                    pen.close();
                }
                Self::Trace(pen.finish(self.rule()))
            }
            Self::Trace(trace) => {
                let mut trace = trace.clone();
                for point in &mut trace.points {
                    *point = place.at(point.map(f64::from)).map(|at| at as f32);
                }
                trace.around = around(&trace.points);
                for corner in trace.hull.iter_mut().flatten() {
                    *corner = place.at(*corner);
                }
                Self::Trace(trace)
            }
        }
    }

    /// What counts as inside where it crosses itself.
    pub fn rule(&self) -> Rule {
        match self {
            Self::Ellipse(_) | Self::Box { .. } => Rule::NonZero,
            Self::Trace(trace) => trace.rule,
        }
    }

    /// Its contours in the order in which they are drawn.
    pub fn contours(&self) -> Vec<Contour> {
        let closed = |start: Point, curves: Vec<Curve>| {
            vec![Contour {
                start,
                curves,
                is_closed: true,
            }]
        };
        match self {
            Self::Ellipse(bounds) => {
                let curves = ellipse(bounds);
                closed(curves[0].start(), curves.to_vec())
            }
            Self::Box { bounds, radii } => {
                let start = corner(bounds, 0, radii[0]).end();
                closed(start, round_box(bounds, radii).collect())
            }
            Self::Trace(trace) => trace.contours(),
        }
    }

    /// The box around its ink where it lands, as small as can be also where it is
    /// round.
    pub fn around(&self, place: &Place) -> Bounds {
        let mut around = Bounds::NOTHING;
        if let Self::Trace(Trace {
            hull: Some(hull), ..
        }) = self
        {
            hull.iter()
                .for_each(|corner| around.meet(place.at(*corner)));
            return around;
        }
        self.any_curve(|curve| {
            let ends = [place.across, place.down].map(|row| curve.reach(row));
            around.meet([ends[0][0], ends[1][0]]);
            around.meet([ends[0][1], ends[1][1]]);
            false
        });
        around
    }

    /// Whether a curve of its edge is what is looked for. A line closes every
    /// contour.
    pub(crate) fn any_curve(&self, mut is: impl FnMut(&Curve) -> bool) -> bool {
        match self {
            Self::Ellipse(bounds) => ellipse(bounds).iter().any(is),
            Self::Box { bounds, radii } => round_box(bounds, radii).any(|curve| is(&curve)),
            Self::Trace(trace) => {
                let mut start = [0.; 2];
                let mut here = start;
                for (verb, curve) in trace.drawn() {
                    if verb == Verb::Move {
                        if here != start && is(&Curve::line(here, start)) {
                            return true;
                        }
                        start = curve.start();
                    } else if is(&curve) {
                        return true;
                    }
                    here = curve.end();
                }
                here != start && is(&Curve::line(here, start))
            }
        }
    }
}

/// The corners of a box, one after the other around it: which of them lie at
/// its far end, across and down.
const CORNERS: [[bool; 2]; 4] = [[false, false], [true, false], [true, true], [false, true]];

/// A quarter of an ellipse around a corner of a box: where it starts to turn on
/// the side that comes before the corner, and where on the one after it.
fn corner(bounds: &Bounds, number: usize, radii: Point) -> Curve {
    let corner =
        [0, 1].map(|axis| [bounds.min, bounds.max][usize::from(CORNERS[number][axis])][axis]);
    let on = |axis: usize| {
        let mut on = corner;
        let inward = if CORNERS[number][axis] { -1. } else { 1. };
        on[axis] += inward * radii[axis];
        on
    };
    // The first and the third side run across, and end at the corners after
    // them.
    let before = 1 - number % 2;
    let weight = std::f64::consts::FRAC_1_SQRT_2;
    Curve::conic(on(before), corner, on(1 - before), weight)
}

fn ellipse(bounds: &Bounds) -> [Curve; 4] {
    let radii = bounds.sides().map(|side| side / 2.);
    [2, 3, 0, 1].map(|number| corner(bounds, number, radii))
}

/// Each side of a box with the corner after it, but nothing that has no length.
fn round_box(bounds: &Bounds, radii: &[Point; 4]) -> impl Iterator<Item = Curve> {
    let corners: [Curve; 4] = std::array::from_fn(|number| corner(bounds, number, radii[number]));
    let sides = (0..4).flat_map(move |number| {
        let next = corners[(number + 1) % 4];
        [Curve::line(corners[number].end(), next.start()), next]
    });
    sides.filter(|curve| curve.start() != curve.end())
}

fn around(points: &[[f32; 2]]) -> Bounds {
    let mut around = Bounds::NOTHING;
    for point in points {
        around.meet(point.map(f64::from));
    }
    around
}

/// Lines and curves drawn one after another. A contour that is left open is
/// filled as if a straight line closed it.
#[derive(Clone, Debug, PartialEq)]
pub struct Trace {
    verbs: Vec<Verb>,
    points: Vec<[f32; 2]>,
    weights: Vec<f32>,
    rule: Rule,
    /// The box around all points.
    around: Bounds,
    /// The corners of a hull around its ink, if it says so.
    hull: Option<Vec<Point>>,
}

/// What the pen does next. All but `Move` start where the last one ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    /// Starts a new contour at one point.
    Move,
    /// A straight line to one point.
    Line,
    /// A parabola with one control point, to a second point.
    Quad,
    /// An arc of an ellipse, a parabola or a hyperbola: a control point, an
    /// end point and one weight.
    Conic,
    /// A cubic curve with two control points, to a third point.
    Cubic,
    /// A straight line back to the start of the contour, which ends there.
    Close,
}

impl Verb {
    /// How many points the verb takes.
    pub fn points(self) -> usize {
        match self {
            Self::Move | Self::Line => 1,
            Self::Quad | Self::Conic => 2,
            Self::Cubic => 3,
            Self::Close => 0,
        }
    }
}

/// What counts as inside where an outline crosses itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Where the outline runs around a point more often one way than the
    /// other.
    NonZero,
    /// Where a line out of the shape crosses the outline an odd number of
    /// times.
    EvenOdd,
}

impl Trace {
    /// `None` when the points and weights don't fit the verbs, or when a
    /// contour doesn't start with a move.
    pub fn new(
        verbs: Vec<Verb>,
        points: Vec<[f32; 2]>,
        weights: Vec<f32>,
        rule: Rule,
    ) -> Option<Self> {
        let mut needed = 0;
        let mut conics = 0;
        let mut drawing = false;
        for &verb in &verbs {
            if !drawing && verb != Verb::Move {
                return None;
            }
            needed += verb.points();
            conics += usize::from(verb == Verb::Conic);
            drawing = verb != Verb::Close;
        }
        (needed == points.len() && conics == weights.len()).then(|| Self {
            around: around(&points),
            verbs,
            points,
            weights,
            rule,
            hull: None,
        })
    }

    /// The same, but it says where its ink ends. Its edge also runs where no ink
    /// is, along lines that go back and forth. All ink is between these points.
    pub fn with_hull(self, hull: Vec<Point>) -> Self {
        Self {
            hull: Some(hull),
            ..self
        }
    }

    /// The box around all points. Curves can stay well inside.
    pub fn around(&self) -> Bounds {
        self.around
    }

    pub fn verbs(&self) -> &[Verb] {
        &self.verbs
    }

    /// The points of all verbs, one after another.
    pub fn points(&self) -> &[[f32; 2]] {
        &self.points
    }

    /// One weight for each conic.
    pub fn weights(&self) -> &[f32] {
        &self.weights
    }

    pub fn rule(&self) -> Rule {
        self.rule
    }

    /// Each verb with what it draws. A move is a line that stays at its point.
    pub fn drawn(&self) -> impl Iterator<Item = (Verb, Curve)> {
        let mut points = self.points.iter().map(|point| point.map(f64::from));
        let mut weights = self.weights.iter().map(|&weight| f64::from(weight));
        let [mut start, mut here] = [[0.; 2]; 2];
        self.verbs.iter().map(move |&verb| {
            let mut next = || points.next().unwrap_or(here);
            let curve = match verb {
                Verb::Move => {
                    start = next();
                    Curve::line(start, start)
                }
                Verb::Line => Curve::line(here, next()),
                Verb::Quad => Curve::quad(here, next(), next()),
                Verb::Conic => {
                    let weight = weights.next().unwrap_or(1.);
                    Curve::conic(here, next(), next(), weight)
                }
                Verb::Cubic => Curve::cubic(here, next(), next(), next()),
                Verb::Close => Curve::line(here, start),
            };
            here = curve.end();
            (verb, curve)
        })
    }

    fn contours(&self) -> Vec<Contour> {
        let mut contours: Vec<Contour> = Vec::new();
        for (verb, curve) in self.drawn() {
            let Some(last) = contours.last_mut().filter(|_| verb != Verb::Move) else {
                contours.push(Contour {
                    start: curve.start(),
                    curves: Vec::new(),
                    is_closed: false,
                });
                continue;
            };
            last.is_closed = verb == Verb::Close;
            if !last.is_closed || curve.start() != curve.end() {
                last.curves.push(curve);
            }
        }
        contours
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trace_holds_exactly_what_its_verbs_take() {
        use Verb::*;
        let trace = |verbs: &[Verb], points, weights: &[f32]| {
            Trace::new(
                verbs.to_vec(),
                vec![[0.; 2]; points],
                weights.to_vec(),
                Rule::NonZero,
            )
        };
        assert!(trace(&[], 0, &[]).is_some());
        assert!(trace(&[Move, Line, Quad, Conic, Cubic, Close], 9, &[0.5]).is_some());
        assert!(trace(&[Move, Line, Close, Move, Line], 4, &[]).is_some());
        assert!(trace(&[Move, Line], 3, &[]).is_none());
        assert!(trace(&[Move, Conic], 3, &[]).is_none());
        assert!(trace(&[Line], 1, &[]).is_none());
        assert!(trace(&[Move, Close, Line], 2, &[]).is_none());
    }

    #[test]
    fn a_trace_knows_the_box_around_its_points_wherever_it_stands() {
        use Verb::*;
        let points = vec![[1., 2.], [9., -3.], [4., 8.]];
        let trace = Trace::new(vec![Move, Quad], points, vec![], Rule::NonZero).unwrap();
        let bounds = |min, max| Bounds { min, max };
        assert_eq!(trace.around(), bounds([1., -3.], [9., 8.]));
        let turned = Place {
            across: [0., -1., 10.],
            down: [1., 0., 20.],
        };
        let Outline::Trace(trace) = Outline::Trace(trace).placed(&turned) else {
            panic!("a trace stays one");
        };
        assert_eq!(trace.around(), bounds([2., 21.], [13., 29.]));
        let nothing = Trace::new(vec![], vec![], vec![], Rule::NonZero).unwrap();
        assert_eq!(nothing.around(), Bounds::NOTHING);
    }

    #[test]
    fn a_trace_can_say_where_its_ink_ends() {
        // The edge runs up to the right and back, and there is no ink between.
        let mut pen = Pen::default();
        pen.polygon([[0., 0.], [4., 0.], [9., -5.], [4., 0.], [4., 2.], [0., 2.]]);
        let plain = pen.finish(Rule::NonZero);
        let told = plain
            .clone()
            .with_hull(vec![[0., 0.], [4., 0.], [4., 2.], [0., 2.]]);
        assert_eq!(told.around(), plain.around());
        let bounds = |min, max| Bounds { min, max };
        let turned = Place {
            across: [0., -1., 10.],
            down: [1., 0., 20.],
        };
        let told = Outline::Trace(told);
        assert_eq!(told.around(&Place::HERE), bounds([0., 0.], [4., 2.]));
        assert_eq!(told.around(&turned), bounds([8., 20.], [10., 24.]));
        let around = told.placed(&turned).around(&Place::HERE);
        assert_eq!(around, bounds([8., 20.], [10., 24.]));
        let nothing = Outline::Trace(plain.with_hull(vec![]));
        assert_eq!(nothing.around(&Place::HERE), Bounds::NOTHING);
    }

    #[test]
    fn a_contour_goes_on_from_where_it_began() {
        use Verb::*;
        let mut pen = Pen::default();
        pen.start([9., 9.]);
        pen.start([1., 1.]);
        pen.line([4., 1.]);
        pen.line([4., 5.]);
        pen.close();
        pen.start([2., 2.]);
        pen.line([2., 2.]);
        let trace = pen.finish(Rule::NonZero);
        assert_eq!(trace.verbs()[..3], [Move, Move, Line]);
        let contours = Outline::Trace(trace).contours();
        let told: Vec<_> = contours
            .iter()
            .map(|contour| (contour.start, contour.curves.len(), contour.is_closed))
            .collect();
        // The line that closes a contour is one of its curves, and so is one
        // that goes nowhere.
        let expected = [
            ([9., 9.], 0, false),
            ([1., 1.], 3, true),
            ([2., 2.], 1, false),
        ];
        assert_eq!(told, expected);
    }

    #[test]
    fn a_box_and_an_ellipse_begin_where_they_say() {
        let bounds = Bounds {
            min: [1., 2.],
            max: [9., 6.],
        };
        let ellipse = &Outline::Ellipse(bounds).contours()[0];
        let starts: Vec<_> = ellipse.curves.iter().map(Curve::start).collect();
        assert_eq!(starts, [[9., 4.], [5., 6.], [1., 4.], [5., 2.]]);
        let round = Outline::Box {
            bounds,
            radii: [[1.; 2], [2.; 2], [0.; 2], [2.; 2]],
        };
        let round = &round.contours()[0];
        let starts: Vec<_> = round.curves.iter().map(Curve::start).collect();
        // The corner at the bottom right is sharp, and no side is left on the
        // left.
        let expected = [
            [2., 2.],
            [7., 2.],
            [9., 4.],
            [9., 6.],
            [3., 6.],
            [1., 4.],
            [1., 3.],
        ];
        assert_eq!(starts, expected);
        assert!(round.is_closed && round.curves[6].end() == round.start);
    }

    #[test]
    fn an_outline_lands_with_its_start_and_its_way() {
        let bounds = Bounds {
            min: [1., 2.],
            max: [9., 6.],
        };
        let round = Outline::Box {
            bounds,
            radii: [[1.; 2], [2.; 2], [0.; 2], [2.; 2]],
        };
        let wider = Place::scaled([3., 0.5]).moved([10., 20.]);
        // A stretched corner is still a quarter of an ellipse.
        let expected = Outline::Box {
            bounds: Bounds {
                min: [13., 21.],
                max: [37., 23.],
            },
            radii: [[3., 0.5], [6., 1.], [0.; 2], [6., 1.]],
        };
        assert_eq!(round.placed(&wider), expected);
        let turned = Place {
            across: [0., -2., 1.],
            down: [3., 0., 1.],
        };
        let mirrored = Place::scaled([-1., 1.]);
        let mut pen = Pen::default();
        pen.start([1., 1.]);
        pen.cubic([2., 5.], [3., -4.], [7., 8.]);
        pen.conic([1., 0.], [2., 2.], 0.6);
        pen.close();
        pen.quad([5., 5.], [9., 1.]);
        let trace = Outline::Trace(pen.finish(Rule::EvenOdd));
        for outline in [Outline::Ellipse(bounds), round, trace, bounds.into()] {
            for place in [wider, turned, mirrored] {
                let there = outline.placed(&place);
                assert_eq!(there.rule(), outline.rule());
                let [before, after] = [&outline, &there].map(Outline::contours);
                assert_eq!(before.len(), after.len());
                for (before, after) in before.iter().zip(&after) {
                    assert_eq!(after.start, place.at(before.start));
                    assert_eq!(after.is_closed, before.is_closed);
                    assert_eq!(after.curves.len(), before.curves.len());
                    for (before, after) in before.curves.iter().zip(&after.curves) {
                        let before = before.placed(&place);
                        let mut frames = before.frame().zip(after.frame());
                        let is_near = |(a, b)| length(minus(a, b)) < 1e-5;
                        assert!(frames.all(is_near), "{outline:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_contour_is_made_of_curves_that_go_on() {
        let [a, b, c] = [[0., 0.], [4., 0.], [4., 3.]];
        let two = vec![Curve::line(a, b), Curve::line(b, c)];
        let open = Contour::new(two.clone(), false).unwrap();
        assert_eq!((open.start, open.curves.len()), (a, 2));
        let closed = Contour::new(two, true).unwrap();
        assert_eq!(closed.curves[2], Curve::line(c, a));
        // It is there already.
        assert_eq!(Contour::new(closed.curves.clone(), true), Some(closed));
        assert_eq!(Contour::new(Vec::new(), true), None);
        assert!(!open.is_point());
        assert!(
            Contour::new(vec![Curve::line(b, b)], true)
                .unwrap()
                .is_point()
        );
    }

    #[test]
    fn an_outline_says_when_it_is_nothing_or_nowhere() {
        let mut pen = Pen::default();
        pen.start([1., 1.]);
        let start = Outline::Trace(pen.finish(Rule::NonZero));
        let square = Outline::from(Bounds::of([1.; 2]));
        assert!(Outline::default().is_empty());
        assert!(!start.is_empty() && !square.is_empty());
        let huge = Place::scaled([1e39; 2]);
        for outline in [start, square] {
            assert!(outline.is_finite() && !outline.placed(&huge).is_finite());
        }
    }

    #[test]
    fn a_box_without_sides_is_a_point() {
        let bounds = Bounds {
            min: [3., 4.],
            max: [3., 4.],
        };
        let radii = [[0.; 2]; 4];
        let point = Outline::Box { bounds, radii };
        let contours = point.contours();
        assert_eq!(contours.len(), 1);
        assert_eq!(contours[0].start, [3., 4.]);
        assert!(contours[0].curves.is_empty() && contours[0].is_closed);
        assert!(!point.holds([3., 4.]));
    }

    #[test]
    fn a_tidied_contour_goes_on_past_what_is_too_short() {
        let line = |points: &[Point]| {
            let lines = points.windows(2).map(|ends| Curve::line(ends[0], ends[1]));
            Contour::new(lines.collect(), false).unwrap()
        };
        // The short lines run any way.
        let hair = 1e-5;
        let bent = line(&[
            [0., 0.],
            [0., hair],
            [100., 0.],
            [100. - hair, 0.],
            [100., 80.],
            [100., 80. - hair],
        ]);
        assert_eq!(
            bent.tidied().curves,
            [
                Curve::line([0., 0.], [100., 0.]),
                Curve::line([100., 0.], [100., 80.])
            ]
        );
        // Many short ones make a long one together.
        let steps: Vec<Point> = (0..=1000).map(|n| [1e6 + f64::from(n) / 8., 0.]).collect();
        let tidied = line(&steps).tidied();
        assert!(tidied.curves.len() < 600);
        assert!((Route::along(&tidied).unwrap().length() - 125.).abs() < 0.25);
        // And one that stays where it is goes nowhere.
        assert!(line(&[[9., 9.], [9., 9. + 1e-7]]).tidied().is_point());
    }
}
