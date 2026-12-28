//! A picture can serve as a texture, just like a photograph. Its pixel grid
//! and crop belong to the source and are independent of where it is shown.

use crate::{Picture, Pixels, Place, Shared, filter::Graph};

#[derive(Clone, Debug, PartialEq)]
pub enum ImageSource {
    Pixels(Pixels),
    Artwork(Shared<Artwork>),
}

impl From<Pixels> for ImageSource {
    fn from(pixels: Pixels) -> Self {
        Self::Pixels(pixels)
    }
}

impl From<Picture> for ImageSource {
    fn from(picture: Picture) -> Self {
        Self::Artwork(Shared::new(Artwork {
            picture,
            filters: Graph::default(),
        }))
    }
}

impl ImageSource {
    pub fn size(&self) -> [u32; 2] {
        match self {
            Self::Pixels(pixels) => pixels.size(),
            Self::Artwork(art) => art.picture.size,
        }
    }
}

/// Finish the picture once on transparency, before sampling it. In particular
/// its blends see nothing of what lies behind the coat or mesh.
#[derive(Clone, Debug, PartialEq)]
pub struct Artwork {
    pub picture: Picture,
    /// Evaluated on the complete grid before it is placed or sampled.
    pub filters: Graph,
}

/// A pixel's center lies half a unit from its corner in each direction.
#[derive(Clone, Debug, PartialEq)]
pub struct ImagePaint {
    pub source: ImageSource,
    /// From pixels of the source to the units of the shape.
    pub place: Place,
    pub sampling: Sampling,
    pub edge: Edge,
    pub opacity: f32,
}

impl ImagePaint {
    pub fn new(source: impl Into<ImageSource>, place: Place) -> Self {
        Self {
            source: source.into(),
            place,
            sampling: Sampling::Bilinear,
            edge: Edge::Clamp,
            opacity: 1.,
        }
    }
}

/// How to reconstruct colors between centers, in premultiplied sRGB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sampling {
    Nearest,
    Bilinear,
    /// Mitchell–Netravali with B = C = 1/3.
    Bicubic,
}

/// What each individual tap outside the image reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Clamp,
    Repeat,
    Transparent,
}
