use crate::{Outline, Pixels, Place, Shared};

/// What a brush leaves along a stroke when its artwork is an image: how much
/// ink lands where. A brush with hard edges leaves an ordinary outline.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    /// Around everything the tone covers, in the shape's units. No ink lands
    /// outside it. It cuts a bent tone. Scattered copies end at their own
    /// edges, so it doesn't cut them once more.
    pub footprint: Shared<Outline>,
    /// How long one pixel is, in the shape's units. The mark was worked out
    /// to look right at this size.
    pub pixel: f32,
    pub tone: Tone,
}

/// How strong the ink is inside the footprint, from 0 to 1. The artwork says
/// it, with pixels that hold coverage.
#[derive(Clone, Debug, PartialEq)]
pub enum Tone {
    /// The artwork bent along the stroke. A pixel shows the point of it that
    /// lies at the pixel's center, also where the artwork shrinks: an average
    /// would take its grain away. Where the mark crosses itself the strongest
    /// tone stays. The outermost tone goes on past the artwork's edge for a
    /// pixel and a half, so that only the footprint cuts the mark. It never
    /// covers another part of the mark.
    Bent(Vec<Ribbon>),
    /// Whole copies of the artwork, laid one after another. Each ends at its
    /// edge, and leaves [`Pixels::coverage`] at a point.
    Scattered {
        artwork: Pixels,
        /// From the artwork's pixels to the shape's units.
        copies: Shared<Vec<Place>>,
        overlap: Overlap,
    },
}

/// What happens where copies overlap. They are combined at each point that is
/// read, and only then averaged over a pixel. Otherwise two copies that share
/// an edge would leave too much along it. Four points in a pixel are enough.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Overlap {
    /// Each copy covers its share of what the others left bare.
    Accumulate,
    /// The strongest tone stays.
    Strongest,
}

impl Overlap {
    /// What two copies leave together at one point.
    #[inline]
    pub fn combine(self, a: f32, b: f32) -> f32 {
        match self {
            Self::Accumulate => a + (1. - a) * b,
            Self::Strongest => a.max(b),
        }
    }
}

/// Artwork and where it is laid.
#[derive(Clone, Debug, PartialEq)]
pub struct Ribbon {
    pub artwork: Pixels,
    pub strips: Shared<Strips>,
}

/// Where the columns of an artwork land along a stroke. An unchanged stroke
/// shares its strips from frame to frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Strips {
    /// Shape units in one unit of the lengths below. It is small where a
    /// stroke is magnified, which keeps their precision.
    pub scale: f32,
    /// One for each contour of the stroke.
    pub pieces: Vec<Piece>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// Cut into this many rows across the stroke, flat triangles between the
    /// columns follow its bends closely enough.
    pub rows: usize,
    pub runs: Vec<Run>,
    pub turns: Vec<Turn>,
}

/// Columns along a smooth part of the stroke. Between two of them the artwork
/// is bent from one to the next.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    columns: Vec<Column>,
    ends: [bool; 2],
}

impl Run {
    /// `None` without any column.
    pub fn new(columns: Vec<Column>, ends: [bool; 2]) -> Option<Self> {
        (!columns.is_empty()).then_some(Self { columns, ends })
    }

    /// One or more.
    pub fn columns(&self) -> &[Column] {
        &self.columns
    }

    /// Whether the mark ends before the first column and after the last one,
    /// instead of going on in another run.
    pub fn ends(&self) -> [bool; 2] {
        self.ends
    }
}

/// One column of the artwork, laid across the stroke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Column {
    /// The middle of the column, on the stroke.
    pub at: [f32; 2],
    /// The direction of the stroke, with length one. The top of the artwork
    /// is on its left.
    pub along: [f32; 2],
    /// From the left edge of the artwork, in its pixels.
    pub x: f32,
    /// How far the artwork's height reaches across the stroke.
    pub width: f32,
}

/// A corner of the stroke. Columns of the artwork sweep around it.
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    pub at: [f32; 2],
    /// The directions the stroke arrives and leaves in, with length one.
    pub along: [[f32; 2]; 2],
    /// How far it turns between them, in radians, clockwise when positive.
    pub angle: f32,
    /// How far the artwork's height reaches across the stroke.
    pub width: f32,
    /// The columns that sweep, from the left edge of the artwork in its
    /// pixels. More than one where a part of the artwork has no room but the
    /// corner itself.
    pub columns: Vec<f32>,
}

impl Turn {
    /// Farthest a flat step may stray from the sweep, in the units of its
    /// strips.
    const STRAY: f32 = 0.01;

    /// How many flat steps follow the sweep closely enough, for columns that
    /// reach `beyond` past the artwork on both sides.
    pub fn steps(&self, beyond: f32) -> usize {
        let reach = self.width / 2. + beyond;
        ((self.angle.abs() / (8. * Self::STRAY / reach).sqrt()).ceil() as usize).max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_copy_counts_once_where_copies_overlap() {
        let [build_up, strongest] = [Overlap::Accumulate, Overlap::Strongest];
        for (rule, expected) in [(build_up, 0.875), (strongest, 0.5)] {
            assert_eq!(rule.combine(rule.combine(0.5, 0.5), 0.5), expected);
            assert_eq!(rule.combine(0.5, 0.), 0.5);
            assert_eq!(rule.combine(1., 0.5), 1.);
        }
        let faint = (0..512).fold(0., |a, _| build_up.combine(a, 1. / 255.));
        assert!((faint - (1. - (254.0_f64 / 255.).powi(512)) as f32).abs() < 1e-6);
    }

    #[test]
    fn a_wider_mark_turns_in_more_steps() {
        let turn = |angle, width| Turn {
            at: [0.; 2],
            along: [[1., 0.], [0., 1.]],
            angle,
            width,
            columns: vec![0.],
        };
        // The middle of a flat step lies reach · (1 - cos(half a step)) inside
        // the arc.
        for (width, beyond) in [(2., 0.), (40., 0.), (40., 1.5), (900., 1.5)] {
            let steps = turn(1.5, width).steps(beyond);
            let stray =
                |steps: usize| (width / 2. + beyond) * (1. - (1.5 / steps as f32 / 2.).cos());
            assert!(stray(steps) <= Turn::STRAY * 1.01);
            assert!(steps == 1 || stray(steps - 1) > Turn::STRAY * 0.99);
        }
        assert_eq!(turn(0., 40.).steps(1.5), 1);
        assert_eq!(turn(-1.5, 40.).steps(0.), turn(1.5, 40.).steps(0.));
    }
}
