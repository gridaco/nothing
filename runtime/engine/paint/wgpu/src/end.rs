//! Where an image ends whose outermost colors go on.
use crate::pixels::{Block, thickness};
use nothing_picture::{Bounds, Place};

/// The image of a scene, as its camera or glass in it sees it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct End {
    /// From the units of the scene to pixels.
    pub(crate) place: Place,
    /// In the units of the scene.
    pub(crate) area: Bounds,
    /// Whether pixels that it cuts into parts have the color of the part inside
    /// all over. If not, they don't count.
    pub(crate) whole: bool,
}

/// An end that is at least so many pixels thick shows the colors of its edges.
const ENOUGH: f64 = 10.;

impl End {
    /// Where it is in pixels.
    pub(crate) fn there(&self) -> Bounds {
        self.place.around(&self.area)
    }

    /// Whether it cuts pixels into parts.
    pub(crate) fn cuts(&self) -> bool {
        !self.place.is_upright() || Block::filled(self.there()).is_none()
    }

    /// What an area shows of it. Past it, that is what lies nearest.
    pub(crate) fn nearest(&self, area: Bounds) -> Bounds {
        let there = self.there();
        let Some(back) = self.place.back().filter(|_| !area.is_empty()) else {
            return Bounds::NOTHING;
        };
        let units = back.around(&area);
        let near = |at: [f64; 2]| {
            [0, 1].map(|axis| at[axis].clamp(self.area.min[axis], self.area.max[axis]))
        };
        let Bounds { min, max } = self.place.around(&Bounds {
            min: near(units.min),
            max: near(units.max),
        });
        // That can be a line or a point. So a pixel more is taken on each side.
        let around = Bounds {
            min: min.map(|at| at - 1.),
            max: max.map(|at| at + 1.),
        };
        around.within(there)
    }

    /// Whether every row and every column of pixels goes on in one color past
    /// it.
    pub(crate) fn goes_on_evenly(&self) -> bool {
        self.place.is_upright()
    }

    /// How often it can be halved, so that its outermost pixels still show the
    /// colors of its edges.
    pub(crate) fn halvings(&self) -> u32 {
        let thickness = thickness(&self.place, &self.area);
        (thickness / ENOUGH).log2().max(0.) as u32
    }

    /// How wide a blur of it can be, in pixels. One that is so much wider than
    /// the end is thick shows hardly anything but the colors past it, so still
    /// wider ones look the same.
    pub(crate) fn widest(&self) -> f64 {
        const TIMES: f64 = 48.;
        let thickness = thickness(&self.place, &self.area);
        thickness.max(2. * ENOUGH) * TIMES
    }

    /// The same on another image. `to` leads there from the pixels of this one.
    pub(crate) fn on(&self, to: &Place) -> Self {
        let place = to.after(&self.place);
        Self { place, ..*self }
    }
}
