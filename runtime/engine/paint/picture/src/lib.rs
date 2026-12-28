//! What one frame shows, worked out completely and as plain data.
//!
//! The engine describes a scene at one moment as a [`Picture`]. A painter
//! turns the picture into pixels and needs nothing else, so two equal
//! pictures paint the same. A picture knows nothing about scene files,
//! fonts, clocks or devices. It says what is seen, not how to paint it.
//!
//! x runs to the right and y runs down. Every length says its units: scene
//! units, the units of a shape or group, or pixels. A thing that holds
//! others gives them its own units, after its [`Place`]. Outlines, images and
//! grids are shared, so a picture is cheap to copy, to compare and to keep.
//!
//! # How colors mix
//!
//! A [`Color`] is stored sRGB with its alpha apart. [`Pixels`] say how theirs
//! are stored. Coats, blends, opacity, masks and clips mix colors as they are
//! stored, each multiplied by its alpha. [`Blend`] has the formula. What shows
//! only in part, by `w` from 0 to 1, leaves `old + (new - old) * w` in all
//! four values, once for everything that limits it.
//!
//! An edge that crosses a pixel covers the share of it that lies inside. That
//! goes for outlines, for the triangles of a [`Mesh`], and for the edges of
//! scenes and footage.
//!
//! Every [`Effect`], what is softened [`Behind`] a group and the average over
//! the opening of a [`Lens`] work in linear sRGB multiplied by alpha. A
//! [`Gradient`] can also interpolate straight colors in light. The steps
//! of a [filter graph](filter::Graph) change spaces explicitly. Each
//! result returns to stored colors before it is laid on anything else.
//!
//! # How images are read
//!
//! The color of a pixel stands at its center. Between the four centers around
//! a point colors change evenly, each multiplied by its alpha, so a color that
//! hides in a see-through pixel tints nothing. Past the outermost centers
//! their colors go on, as far as the image shows. Where an image shrinks, a
//! painter may average the pixels that fall together. These defaults
//! apply to a new [`ImagePaint`]. Its [`Sampling`] and [`Edge`] can change
//! how each tap is read.

mod bounds;
mod coverage;
mod effect;
mod extent;
pub mod filter;
mod image;
mod ink;
mod item;
mod mark;
mod outline;
mod pixels;
mod place;
mod point;
mod shared;
mod space;
pub mod vector;
mod video;

pub use bounds::Bounds;
pub use coverage::{Clip, Mask, Reading};
pub use effect::{
    Behind, BoxShadow, Effect, GAUSSIAN_DEVIATIONS, Look, Shader, Shadow, Value, Within,
};
pub use image::{Artwork, Edge, ImagePaint, ImageSource, Sampling};
pub use ink::{Blend, Color, ColorSpace, Fill, Gradient, Ink, Ramp, Spread, Stop};
pub use item::{
    Bent, Drawing, Grid, Group, Item, Items, Iter, Kind, Merged, Mesh, OpenGroup, Shape, Standing,
};
pub use mark::{Column, Mark, Overlap, Piece, Ribbon, Run, Strips, Tone, Turn};
pub use outline::{
    Cap, Contour, Curve, Heading, Join, Joint, Merge, Outline, Pen, Route, Rule, Stroke, Trace,
    Verb,
};
pub use pixels::{Alpha, Format, Pixels};
pub use place::Place;
pub use point::{Sample, Shade};
pub use shared::Shared;
pub use space::{Lens, Plane, Pose, Seen, Space, TooFar, View};
pub use vector::Point;
pub use video::{video_color, video_tones};

/// One frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// Pixels across and down.
    pub size: [u32; 2],
    /// Pixels per scene unit, across and down. The scene starts at the top
    /// left corner.
    pub scale: [f64; 2],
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
                content: Content::Flat {
                    view: Place::HERE,
                    items,
                },
                effects: Vec::new(),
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
    pub content: Content,
    /// What its camera makes of the finished image, first to last. Lengths and
    /// points are in scene units, whatever the view does. The image ends at the
    /// edges of the scene, and past them its outermost colors go on, for each
    /// step anew.
    pub effects: Vec<Effect>,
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
