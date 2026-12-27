use crate::{Pixels, Place};

/// Stored sRGB red, green and blue, and an alpha that is not multiplied in.
/// Each runs from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub alpha: f32,
}

/// How a color `s` with the alpha `u` lies on a color `d` with the alpha `v`.
/// It leaves the alpha `u + v - u * v`, and in each channel, multiplied by
/// that alpha, `u * (1 - v) * s + v * (1 - u) * d + u * v * b`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Blend {
    /// Covers it, as far as the color is opaque: `b = s`.
    Normal,
    /// Darkens it, the product of both: `b = s * d`.
    Multiply,
    /// Lightens it, the product of both negatives: `b = s + d - s * d`.
    Screen,
}

/// One coat over a whole shape.
#[derive(Clone, Debug, PartialEq)]
pub struct Ink {
    pub fill: Fill,
    /// How the coat lies on the coats below it. The lowest coat has none
    /// below, so its blend is how the finished coats lie on what is below the
    /// shape.
    pub blend: Blend,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    Color(Color),
    Gradient(Gradient),
    /// An image whose pixels stand at `place` in the shape's units. Its
    /// outermost colors go on past its edge, all over the shape.
    Image {
        pixels: Pixels,
        place: Place,
    },
}

/// Colors that follow each other along a ramp. Stored, not multiplied by
/// alpha, they change evenly from stop to stop. The end stops go on past
/// both ends of the ramp.
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    /// Where on the ramp each point of the shape is.
    pub ramp: Ramp,
    /// Two or more, in order. Where two stand at the same position, the
    /// color changes at once.
    pub stops: Vec<Stop>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    /// From 0 to 1 along the ramp.
    pub at: f32,
    pub color: Color,
}

/// Ramps in the shape's units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ramp {
    /// From one point to another.
    Linear { from: [f32; 2], to: [f32; 2] },
    /// Outward from a center to a circle.
    Radial { center: [f32; 2], radius: f32 },
    /// Clockwise around a center, once, starting to its right.
    Sweep { center: [f32; 2] },
    /// Outward from a center to a diamond with these half axes.
    Diamond { center: [f32; 2], radii: [f32; 2] },
}
