//! Where an image ends whose outermost colors go on.
use crate::pixels::{Area, ToPixels};

/// The image of a scene, as glass sees it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct End {
    /// From the units of the scene to pixels.
    pub(crate) place: ToPixels,
    /// In the units of the scene.
    pub(crate) area: Area,
}

/// An end that is at least so many pixels thick shows the colors of its edges.
const ENOUGH: f64 = 10.;

impl End {
    /// Where it is in pixels.
    pub(crate) fn there(&self) -> Area {
        self.place.area_of(&self.area)
    }

    /// Whether every row and every column of pixels goes on in one color past
    /// it.
    pub(crate) fn goes_on_evenly(&self) -> bool {
        self.place.is_upright()
    }

    /// How often it can be halved, so that its outermost pixels still show the
    /// colors of its edges.
    pub(crate) fn halvings(&self) -> u32 {
        let thickness = self.place.thickness(&self.area);
        (thickness / ENOUGH).log2().max(0.) as u32
    }

    /// How wide a blur of it can be, in pixels. One that is so much wider than
    /// the end is thick shows hardly anything but the colors past it, so still
    /// wider ones look the same.
    pub(crate) fn widest(&self) -> f64 {
        const TIMES: f64 = 48.;
        let thickness = self.place.thickness(&self.area);
        thickness.max(2. * ENOUGH) * TIMES
    }

    /// The same on another image. `to` leads there from the pixels of this one.
    pub(crate) fn on(&self, to: &ToPixels) -> Self {
        let place = to.after(&self.place);
        Self { place, ..*self }
    }
}
