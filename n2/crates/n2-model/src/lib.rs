//! n2-model — the `anchor` model crate (formerly the model-v2 proving lab).
//!
//! Implements the model of `archive/model-v2/models/anchor.md` (the archived spec draft),
//! proven by the experiment ledger of `archive/model-v2/anchor/README.md`:
//! - rotation-in-flow (both semantics behind [`resolve::RotationInFlow`])
//! - the agent text IR ([`textir`])
//! - the resolver ([`resolve`])
//!
//! Consumed as a library by `n2` (the engine); serialization
//! (`Op`/`ResizeDrag`/`Axis`) is gated behind the optional `serde` feature.
//! This crate stays skia-free — backends live in its consumers.

pub mod animation;
pub mod math;
pub mod measure;
pub mod model;
pub mod ops;
pub mod path;
pub mod pick;
pub mod properties;
pub mod renderability;
pub mod resolve;
pub mod rounded_box;
pub mod scene_xml;
pub mod scene_xml_source;
pub mod svg_animation;
pub mod svgout;
pub mod text_layout;
pub mod textir;
