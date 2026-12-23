/// The edge of a shape, in the shape's units. The ellipse and the corners
/// are exact, not made of short lines.
#[derive(Clone, Debug, PartialEq)]
pub enum Outline {
    Ellipse(Bounds),
    /// A box. Each corner is a quarter of an ellipse, with a radius across and
    /// one down, clockwise from the top left. Zeros leave the corner sharp.
    Box {
        bounds: Bounds,
        radii: [[f32; 2]; 4],
    },
    Trace(Trace),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    /// The top left corner.
    pub min: [f32; 2],
    /// The bottom right corner.
    pub max: [f32; 2],
}

impl Bounds {
    /// Whether there is nothing inside.
    pub fn is_empty(&self) -> bool {
        !(0..2).all(|axis| self.min[axis] < self.max[axis])
    }
}

/// Lines and curves drawn one after another. A contour that is left open is
/// filled as if a straight line closed it.
#[derive(Clone, Debug, PartialEq)]
pub struct Trace {
    verbs: Vec<Verb>,
    points: Vec<[f32; 2]>,
    weights: Vec<f32>,
    rule: Rule,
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
        (needed == points.len() && conics == weights.len()).then_some(Self {
            verbs,
            points,
            weights,
            rule,
        })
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
}
