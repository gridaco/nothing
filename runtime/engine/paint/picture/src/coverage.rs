use crate::{Bent, Outline, Place};
use std::sync::Arc;

/// Limits a group to where something else is.
#[derive(Clone, Debug, PartialEq)]
pub enum Mask {
    /// Inside an outline that stands somewhere in the group.
    Outline { place: Place, outline: Arc<Outline> },
    /// Where a bent picture lands, whatever it shows there. In the group's
    /// units.
    Silhouette(Bent),
    /// Where something is painted. [`Standing::mask`](crate::Standing) holds
    /// what paints it, in the group's units.
    Painted(Reading),
}

/// What of a painted mask lets the group show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    /// Its alpha: the more opaque, the more shows.
    Alpha,
    /// Its brightness times its alpha: white shows everything and black
    /// nothing. Stored red, green and blue count 0.2126, 0.7152 and 0.0722.
    Brightness,
}

/// Limits a group to where bent pictures are, by their alpha.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    /// In the group's units. Together they cover as much as if they were
    /// painted on each other.
    pub by: Vec<Bent>,
    /// The group shows only where they are not.
    pub inverted: bool,
}
