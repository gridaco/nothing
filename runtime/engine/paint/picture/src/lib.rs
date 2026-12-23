//! What one frame shows, worked out completely and as plain data.
//!
//! The engine describes a scene at one moment as a [`Picture`]. A painter
//! turns the picture into pixels and needs nothing else, so two equal
//! pictures paint the same. A picture knows nothing about scene files,
//! fonts, clocks or devices. It says what is seen, not how to paint it.
//!
//! x runs to the right and y runs down. Every length says its units: scene
//! units, the units of a shape or group, or pixels. A thing that holds
//! others gives them its own units, after its [`Place`]. Colors are stored
//! sRGB with alpha apart. Outlines, pixels and grids are shared, so a picture
//! is cheap to copy, to compare and to keep.

mod coverage;
mod effect;
mod ink;
mod item;
mod mark;
mod outline;
mod pixels;
mod place;
mod shared;
mod space;

pub use coverage::{Clip, Mask, Reading};
pub use effect::{Behind, BoxShadow, Effect, Shadow};
pub use ink::{Blend, Color, Fill, Gradient, Ink, Ramp, Stop};
pub use item::{
    Bent, Drawing, Grid, Group, Item, Items, Iter, Kind, Merged, Mesh, OpenGroup, Shape, Standing,
};
pub use mark::{Column, Mark, Overlap, Piece, Ribbon, Run, Strips, Tone, Turn};
pub use outline::{Bounds, Outline, Rule, Trace, Verb};
pub use pixels::{Alpha, Format, Pixels};
pub use place::Place;
pub use shared::Shared;
pub use space::{Lens, Plane, Sheet, Space};

/// One frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// Pixels across and down.
    pub size: [u32; 2],
    /// Pixels per scene unit, across and down. The scene starts at the top
    /// left corner.
    pub scale: [f32; 2],
    pub scene: Scene,
}

impl Picture {
    /// Nothing but these things, one unit to a pixel.
    pub fn of(size: [u32; 2], items: Items) -> Self {
        Self {
            size,
            scale: [1.; 2],
            scene: Scene {
                extent: size.map(f64::from),
                background: None,
                softens: false,
                content: Content::Flat {
                    view: Place::HERE,
                    items,
                },
            },
        }
    }
}

/// What a scene shows inside its own edges.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    /// Scene units across and down. Nothing shows past these edges.
    pub extent: [f64; 2],
    /// Lies under everything. `None` leaves the scene see-through.
    pub background: Option<Color>,
    /// Whether something in it softens what is below, in this frame or in
    /// another one. A painter that gives such a scene an image of its own can
    /// do so in every frame, so that nothing jumps when the softening starts.
    pub softens: bool,
    pub content: Content,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    /// Things that lie on each other in the order they are listed.
    Flat {
        /// What the camera does. It moves everything in the scene alike and
        /// is kept apart from where the things themselves stand.
        view: Place,
        items: Items,
    },
    /// Planes that stand in space and are seen through a lens.
    Space(Space),
}
