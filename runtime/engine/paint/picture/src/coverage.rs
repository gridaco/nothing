use crate::{Bent, Mesh, Outline, Place, Shared};

/// Limits a group to where something else is.
#[derive(Clone, Debug, PartialEq)]
pub enum Mask {
    /// Inside an outline that stands somewhere in the group.
    Outline {
        place: Place,
        outline: Shared<Outline>,
    },
    /// Inside the triangles of a mesh, in the group's units.
    Silhouette(Mesh),
    /// Where something is painted. [`Standing::mask`](crate::Standing::mask)
    /// holds what paints it, in the group's units. Only
    /// [`Items::close_masked`](crate::Items::close_masked) makes one, because
    /// it takes both together.
    #[non_exhaustive]
    Painted { reading: Reading },
}

/// What of a painted mask lets the group show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    /// Its alpha: the more opaque, the more shows.
    Alpha,
    /// Its brightness times its alpha: white shows everything and black
    /// nothing. Stored red, green and blue count 0.2126, 0.7152 and 0.0722.
    Brightness,
    /// Luminance in linear sRGB times alpha.
    Luminance,
}

/// Limits a group to where bent images are, by their alpha.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    /// In the group's units. Together they cover as much as if they were
    /// painted on each other.
    pub by: Vec<Bent>,
    /// The group shows only where they are not.
    pub inverted: bool,
}
