use crate::{Outline, Pixels, Place};
use std::sync::Arc;

/// What a brush with a picture of its tone leaves along a stroke: how much
/// ink lands where. A brush with hard edges leaves an ordinary outline.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    /// Around everything the tone covers, in the shape's units. No ink lands
    /// outside it.
    pub footprint: Arc<Outline>,
    /// How long one pixel is, in the shape's units. The mark was worked out
    /// to look right at this size.
    pub pixel: f32,
    pub tone: Tone,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Tone {
    /// The artwork bent along the stroke. Where the mark crosses itself the
    /// strongest tone stays.
    Bent(Vec<Ribbon>),
    /// Whole copies of the artwork, laid one after another.
    Scattered {
        artwork: Pixels,
        /// From the artwork's pixels to the shape's units.
        copies: Vec<Place>,
        overlap: Overlap,
    },
}

/// What happens where copies overlap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlap {
    /// Each copy covers its share of what the others left bare.
    Accumulate,
    /// The strongest tone stays.
    Strongest,
}

/// Artwork and where it is laid.
#[derive(Clone, Debug, PartialEq)]
pub struct Ribbon {
    pub artwork: Pixels,
    pub strips: Arc<Strips>,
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
    pub columns: Vec<Column>,
    /// Whether the mark ends before the first column and after the last one,
    /// instead of going on in another run.
    pub ends: [bool; 2],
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
