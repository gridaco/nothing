//! Shaders that authors write for a step in a list of effects.
//!
//! An author's file has a function that says which color belongs at a point. The
//! description of a scene links the file and gives the function its values.
mod read;
mod words;

pub use read::{Control, Kind, Program};
