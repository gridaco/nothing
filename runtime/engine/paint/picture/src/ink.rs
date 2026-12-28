use crate::{ImagePaint, Place, Shared};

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
#[repr(u32)]
pub enum Blend {
    /// Covers it, as far as the color is opaque: `b = s`.
    Normal = 0,
    /// Darkens it, the product of both: `b = s * d`.
    Multiply = 1,
    /// Lightens it, the product of both negatives: `b = s + d - s * d`.
    Screen = 2,
    Overlay = 3,
    Darken = 4,
    Lighten = 5,
    ColorDodge = 6,
    ColorBurn = 7,
    HardLight = 8,
    SoftLight = 9,
    Difference = 10,
    Exclusion = 11,
    Hue = 12,
    Saturation = 13,
    Color = 14,
    Luminosity = 15,
    /// Add all four premultiplied components, saturating at one.
    PlusLighter = 16,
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
    Image(ImagePaint),
}

/// How to continue a ramp outside the unit interval.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spread {
    Pad,
    Repeat,
    Reflect,
}

/// Straight colors change evenly in this space. Alpha always varies linearly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorSpace {
    Srgb,
    Linear,
}

/// Colors that follow each other along a ramp.
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    pub place: Place,
    pub spread: Spread,
    pub space: ColorSpace,
    /// Where on the ramp each point of the paint is.
    pub ramp: Ramp,
    /// Two or more, in order. Where two stand at the same position, the
    /// color changes at once.
    pub stops: Shared<Vec<Stop>>,
}

impl Gradient {
    /// An ordinary ramp in the shape's units, extended by its end colors.
    pub fn new(ramp: Ramp, stops: Vec<Stop>) -> Option<Self> {
        let ordered = stops.windows(2).all(|pair| pair[0].at <= pair[1].at);
        let valid = stops.iter().all(|stop| (0. ..=1.).contains(&stop.at));
        (stops.len() >= 2 && ordered && valid).then(|| Self {
            place: Place::HERE,
            spread: Spread::Pad,
            space: ColorSpace::Srgb,
            ramp,
            stops: stops.into(),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    /// From 0 to 1 along the ramp.
    pub at: f32,
    pub color: Color,
}

/// Ramps in paint units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ramp {
    /// From one point to another.
    Linear { from: [f32; 2], to: [f32; 2] },
    /// Outward from a center to a circle.
    Radial { center: [f32; 2], radius: f32 },
    /// Circles whose centers and radii vary together. At a point reached
    /// twice, take the later circle with a nonnegative radius.
    TwoCircle {
        focus: [f32; 2],
        start_radius: f32,
        center: [f32; 2],
        radius: f32,
    },
    /// Clockwise around a center, once, starting to its right.
    Sweep { center: [f32; 2] },
    /// Outward from a center to a diamond with these half axes.
    Diamond { center: [f32; 2], radii: [f32; 2] },
}
