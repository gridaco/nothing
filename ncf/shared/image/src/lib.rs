//! The NCF still-image contract. No filesystem, project clock or GPU state.
//! Reference validation is available without codecs. The `read` feature
//! adds raster decoding and SVG trees. The default `decode` feature adds
//! the CPU SVG renderer used by the standalone preview.
mod format;
pub use format::{Format, reference};

#[cfg(feature = "read")]
mod color;
#[cfg(feature = "read")]
mod decode;
#[cfg(feature = "read")]
pub mod gif;
#[cfg(feature = "read")]
mod jpeg;
#[cfg(feature = "read")]
pub mod png;
#[cfg(feature = "read")]
pub mod svg;
#[cfg(feature = "read")]
pub mod webp;
#[cfg(feature = "read")]
pub use decode::*;
