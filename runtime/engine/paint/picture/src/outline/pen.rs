//! Draws a trace.
use super::{Curve, Rule, Trace, Verb};
use crate::Point;

/// Draws a trace, one line or curve after another. What follows a closed
/// contour without a start of its own begins where that one did.
#[derive(Clone, Debug, Default)]
pub struct Pen {
    verbs: Vec<Verb>,
    points: Vec<[f32; 2]>,
    weights: Vec<f32>,
    /// Where the last contour began.
    start: [f32; 2],
}

impl Pen {
    /// Lift the pen and begin a contour here.
    pub fn start(&mut self, at: Point) {
        self.start = at.map(|at| at as f32);
        self.verbs.push(Verb::Move);
        self.points.push(self.start);
    }

    fn draw<const N: usize>(&mut self, verb: Verb, points: [Point; N]) {
        if self.verbs.last().is_none_or(|&verb| verb == Verb::Close) {
            self.verbs.push(Verb::Move);
            self.points.push(self.start);
        }
        self.verbs.push(verb);
        self.points
            .extend(points.map(|point| point.map(|at| at as f32)));
    }

    pub fn line(&mut self, to: Point) {
        self.draw(Verb::Line, [to]);
    }

    /// A parabola with one point that pulls it.
    pub fn quad(&mut self, bend: Point, to: Point) {
        self.draw(Verb::Quad, [bend, to]);
    }

    /// An arc of an ellipse, a parabola or a hyperbola. The weight says how hard
    /// the point in the middle pulls it.
    pub fn conic(&mut self, bend: Point, to: Point, weight: f64) {
        self.draw(Verb::Conic, [bend, to]);
        self.weights.push(weight as f32);
    }

    pub fn cubic(&mut self, leave: Point, arrive: Point, to: Point) {
        self.draw(Verb::Cubic, [leave, arrive, to]);
    }

    /// A straight line back to where the contour began.
    pub fn close(&mut self) {
        if self.verbs.last().is_some_and(|&verb| verb != Verb::Close) {
            self.verbs.push(Verb::Close);
        }
    }

    /// A curve that begins where the pen is.
    pub fn curve(&mut self, curve: &Curve) {
        let mut frame = curve.frame().skip(1);
        let mut next = || frame.next().unwrap_or_else(|| curve.end());
        match curve.points().len() {
            2 => self.line(next()),
            3 => match curve.pull() {
                1. => self.quad(next(), next()),
                weight => self.conic(next(), next(), weight),
            },
            _ => self.cubic(next(), next(), next()),
        }
    }

    /// A closed contour of straight lines.
    pub fn polygon(&mut self, points: impl IntoIterator<Item = Point>) {
        let mut points = points.into_iter();
        if let Some(first) = points.next() {
            self.start(first);
            points.for_each(|point| self.line(point));
            self.close();
        }
    }

    /// Curves that go on from each other, as a contour that is closed. Those
    /// that go nowhere are left out.
    pub fn ring<'a>(&mut self, curves: impl IntoIterator<Item = &'a Curve>) {
        let rounded = |at: Point| at.map(|at| at as f32);
        let mut curves = (curves.into_iter())
            .filter(|curve| {
                curve
                    .frame()
                    .any(|at| rounded(at) != rounded(curve.start()))
            })
            .peekable();
        let Some(start) = curves.peek().map(|first| first.start()) else {
            return;
        };
        self.start(start);
        while let Some(curve) = curves.next() {
            // Closing it draws the last line.
            let closes = curve.is_line() && rounded(curve.end()) == rounded(start);
            if !closes || curves.peek().is_some() {
                self.curve(curve);
            }
        }
        self.close();
    }

    pub fn finish(self, rule: Rule) -> Trace {
        let trace = Trace::new(self.verbs, self.points, self.weights, rule);
        trace.expect("a pen draws what its verbs take")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_follows_a_closed_contour_begins_where_it_did() {
        let mut pen = Pen::default();
        pen.start([1., 2.]);
        pen.line([5., 2.]);
        pen.close();
        pen.close();
        pen.quad([3., 4.], [1., 8.]);
        let trace = pen.finish(Rule::EvenOdd);
        assert_eq!(
            trace.verbs(),
            [Verb::Move, Verb::Line, Verb::Close, Verb::Move, Verb::Quad]
        );
        let points = [[1., 2.], [5., 2.], [1., 2.], [3., 4.], [1., 8.]];
        assert_eq!(trace.points(), points);
    }

    #[test]
    fn a_part_of_a_conic_is_written_with_one_weight() {
        let whole = Curve::conic([10., 0.], [10., 10.], [0., 10.], 0.5_f64.sqrt());
        let mut pen = Pen::default();
        pen.start(whole.at(0.));
        pen.curve(&whole.part(0., 0.3));
        pen.curve(&whole.part(0.3, 1.));
        let trace = pen.finish(Rule::NonZero);
        // Both are still arcs of the same circle.
        let [from, bend, middle, ..] = trace.points()[..] else {
            panic!("a move and two conics take five points");
        };
        let weight = f64::from(trace.weights()[0]);
        let part = Curve::conic(
            from.map(f64::from),
            bend.map(f64::from),
            middle.map(f64::from),
            weight,
        );
        for step in 0..=10 {
            let [x, y] = part.at(f64::from(step) / 10.);
            assert!((x.hypot(y) - 10.).abs() < 1e-5);
        }
    }
}
