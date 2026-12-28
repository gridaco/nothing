//! The NCF still-image contract. No filesystem, project clock or GPU state.
//! Keep reference validation available without the decoder feature.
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
