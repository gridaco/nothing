//! Paints a [Picture] on a graphics card.
//!
//! The README of `engine/paint` goes through these modules with a picture, and
//! says which rules all of them keep.
mod average;
mod bindings;
mod cut;
mod edge;
mod effects;
mod end;
mod fill;
mod footage;
mod lens;
pub mod look;
mod mark;
mod paint;
mod pixels;
mod plan;
mod pool;
mod portions;
mod recorder;
mod shader;
mod sheet;
mod soften;
mod split;
#[cfg(test)]
mod testing;
mod textures;
mod works;

pub use average::Quality;
#[cfg(doc)]
use nothing_picture::Picture;
pub use paint::Painter;
pub use shader::{AuthorShader, Mistake, own_shader};
