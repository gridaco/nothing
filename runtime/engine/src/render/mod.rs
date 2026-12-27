//! How the frames of a film are painted.
pub(crate) mod affine;
pub(crate) mod channels;
pub(crate) mod face;
pub(crate) mod gpu;
#[cfg(feature = "host-audio")]
pub mod interface;
pub(crate) mod ncf;
pub(crate) mod path_trace;
