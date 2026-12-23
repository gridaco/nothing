//! Paints a picture with Skia, on the device or on the processor.
#[cfg(feature = "skia-gpu")]
mod aperture;
mod behind;
mod bent;
mod effect;
mod ink;
pub(super) mod mark;
mod outline;
mod pixels;
mod ramp;
mod scene;
mod space;

use super::path::rasterize_in;
use crate::graphics::Raster;
use anyhow::Result;
pub(super) use ink::blend_mode;
pub(crate) use mark::BrushBatch;
use nothing_picture::Picture;
pub(super) use scene::{Part, own_size};
use skia_safe::{Canvas, ColorSpace};

/// What stays from one picture to the next. Drop it as a unit on reset,
/// failed recording or device replacement.
#[derive(Default)]
pub(crate) struct Kept {
    images: pixels::Images,
    paths: outline::Paths,
    #[cfg(feature = "skia-gpu")]
    masks: std::cell::RefCell<mark::Masks>,
}

impl Kept {
    /// Let go of what belongs to outlines and pixels that are gone.
    pub(crate) fn sweep(&self) {
        self.images.sweep();
        self.paths.sweep();
    }
}

/// Paint a picture on a canvas of its size. `brushes` paints marks on the
/// device. Without it the processor does.
pub(super) fn paint(
    canvas: &Canvas,
    kept: &Kept,
    brushes: Option<&BrushBatch<'_>>,
    picture: &Picture,
) -> Result<()> {
    paint_part(canvas, kept, brushes, picture, Part::All)
}

/// Paint a part of a picture, on top of what is there already.
pub(super) fn paint_part(
    canvas: &Canvas,
    kept: &Kept,
    brushes: Option<&BrushBatch<'_>>,
    picture: &Picture,
    part: Part,
) -> Result<()> {
    let tools = scene::Tools {
        kept,
        brushes,
        filtered: false,
    };
    scene::paint(canvas, tools, picture, part)
}

/// Paint a picture on the processor.
pub(super) fn raster(picture: &Picture, kept: &Kept) -> Result<Raster> {
    let srgb = Some(ColorSpace::new_srgb());
    let raster = rasterize_in(picture.size, [0; 2], srgb, |canvas| {
        paint(canvas, kept, None, picture)
    })?;
    kept.sweep();
    Ok(raster)
}
