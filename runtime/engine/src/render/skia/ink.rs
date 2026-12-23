//! Shapes and the inks on them.
use super::{
    Kept,
    outline::{color, matrix},
    ramp,
};
use anyhow::{Context, Result};
use nothing_picture::{Blend, Fill, Ink, Outline};
use skia_safe::{
    BlendMode, Canvas, Color, FilterMode, Paint, SamplingOptions, TileMode, canvas::SaveLayerRec,
};
use std::sync::Arc;

pub(in crate::render) fn blend_mode(blend: Blend) -> BlendMode {
    match blend {
        Blend::Normal => BlendMode::SrcOver,
        Blend::Multiply => BlendMode::Multiply,
        Blend::Screen => BlendMode::Screen,
    }
}

/// One coat without its blend.
pub(in crate::render) fn paint(_canvas: &Canvas, kept: &Kept, ink: &Ink) -> Result<Paint> {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    match &ink.fill {
        Fill::Color(fill) => {
            paint.set_color4f(color(fill), None);
        }
        Fill::Gradient(gradient) => {
            #[cfg(feature = "skia-gpu")]
            let graphite = _canvas.recorder().is_some();
            #[cfg(not(feature = "skia-gpu"))]
            let graphite = false;
            paint.set_shader(ramp::shader(gradient, graphite)?);
        }
        Fill::Image { pixels, place } => {
            let shader = kept
                .images
                .image(pixels)?
                .to_shader(
                    (TileMode::Clamp, TileMode::Clamp),
                    SamplingOptions::from(FilterMode::Linear),
                    &matrix(place),
                )
                .context("create the shader of an image")?;
            paint.set_shader(shader);
        }
    }
    Ok(paint)
}

pub(super) fn fill_outline(
    canvas: &Canvas,
    kept: &Kept,
    outline: &Arc<Outline>,
    inks: &[Ink],
) -> Result<()> {
    let Some((first, upper)) = inks.split_first() else {
        return Ok(());
    };
    let coverage = kept.paths.path(outline);
    let mut bottom = paint(canvas, kept, first)?;
    let blend = blend_mode(first.blend);
    if upper.is_empty() {
        bottom.set_blend_mode(blend);
        canvas.draw_path(&coverage, &bottom);
        return Ok(());
    }
    // Assemble the coats once, then keep them through the coverage alpha.
    let bounds = coverage.compute_tight_bounds().with_outset((1., 1.));
    let mut composite = Paint::default();
    composite.set_blend_mode(blend);
    let state = canvas.save_layer(&SaveLayerRec::default().bounds(&bounds).paint(&composite));
    canvas.draw_paint(&bottom);
    for ink in upper {
        let mut upper = paint(canvas, kept, ink)?;
        upper.set_blend_mode(blend_mode(ink.blend));
        canvas.draw_paint(&upper);
    }
    // Coverage is drawn into a transparent layer once. Drawing a path
    // directly with DstIn would preserve destination outside the path.
    let mut inside = Paint::default();
    inside.set_blend_mode(BlendMode::DstIn);
    canvas.save_layer(&SaveLayerRec::default().bounds(&bounds).paint(&inside));
    let mut white = Paint::default();
    white.set_color(Color::WHITE).set_anti_alias(true);
    canvas.draw_path(&coverage, &white);
    canvas.restore_to_count(state);
    Ok(())
}
