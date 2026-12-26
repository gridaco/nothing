//! The NCF still-image contract. No filesystem, project clock or GPU state.
//! Keep reference validation available without the decoder feature.
mod format;
pub use format::{Format, reference};

#[cfg(feature = "decode")]
mod color;
#[cfg(feature = "decode")]
mod decode;
#[cfg(feature = "decode")]
pub mod gif;
#[cfg(feature = "decode")]
mod jpeg;
#[cfg(feature = "decode")]
pub mod png;
#[cfg(feature = "decode")]
pub mod svg;
#[cfg(feature = "decode")]
pub mod webp;
#[cfg(feature = "decode")]
pub use decode::*;
