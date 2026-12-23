//! Paints what a scene describes with Skia.
mod bent;
mod effect;
mod ink;
pub(super) mod mark;
mod outline;
mod pixels;
mod ramp;

use anyhow::Result;
pub(super) use bent::Surface;
pub(super) use ink::blend_mode;
pub(crate) use mark::BrushBatch;
use nothing_picture::{Bent, BoxShadow, Clip, Effect, Ink, Mark, Outline, Pixels};
use outline::Paths;
use pixels::Images;
use skia_safe::{BlendMode, Canvas, Paint, Rect, canvas::SaveLayerRec};
use std::sync::Arc;

/// What stays from one picture to the next.
#[derive(Default)]
pub(crate) struct Kept {
    images: Images,
    paths: Paths,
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

pub(super) fn fill(
    canvas: &Canvas,
    kept: &Kept,
    outline: &Arc<Outline>,
    inks: &[Ink],
) -> Result<()> {
    ink::fill_outline(canvas, kept, outline, inks)
}

/// Lay the coats of a stroke through a brush mark. `filtered` says that an
/// effect applies to what is painted here.
pub(super) fn mark(
    canvas: &Canvas,
    kept: &Kept,
    brushes: Option<&BrushBatch<'_>>,
    filtered: bool,
    mark: &Mark,
    inks: &[Ink],
) -> Result<()> {
    mark::paint(canvas, kept, brushes, filtered, mark, inks)
}

pub(super) fn box_shadow(canvas: &Canvas, kept: &Kept, shadow: &BoxShadow) -> Result<()> {
    effect::box_shadow(canvas, &kept.paths, shadow)
}

pub(super) fn effects(canvas: &Canvas, effects: &[Effect]) -> Result<Option<usize>> {
    effect::begin(canvas, effects)
}

pub(super) fn footage(canvas: &Canvas, kept: &Kept, pixels: &Pixels) -> Result<()> {
    pixels::draw(canvas, &kept.images, pixels)
}

pub(super) fn bent(canvas: &Canvas, kept: &Kept, bent: &Bent, surface: Surface) -> Result<()> {
    bent::draw(canvas, &kept.images, bent, surface)
}

pub(super) fn bent_bounds(bent: &Bent) -> Rect {
    bent::bounds(bent)
}

/// Keep what is painted so far only where the clip shows it.
pub(super) fn clip(canvas: &Canvas, kept: &Kept, clip: &Clip) -> Result<()> {
    let mut paint = Paint::default();
    paint.set_blend_mode(if clip.inverted {
        BlendMode::DstOut
    } else {
        BlendMode::DstIn
    });
    let state = canvas.save_layer(&SaveLayerRec::default().paint(&paint));
    for picture in &clip.by {
        bent::draw(canvas, &kept.images, picture, Surface::Composite)?;
    }
    canvas.restore_to_count(state);
    Ok(())
}
