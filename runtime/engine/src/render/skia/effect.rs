//! Blurs and shadows.
use super::outline::{Paths, color, path};
use anyhow::{Context, Result};
use nothing_picture::{BoxShadow, Effect, Shadow};
use skia_safe::{
    BlendMode, Canvas, Color, Color4f, ColorSpace, ImageFilter, Paint,
    canvas::{SaveLayerFlags, SaveLayerRec},
    color_filters, image_filters,
};

/// Open the layers that change what is painted into them. Restoring to the
/// returned state applies the effects.
pub(super) fn begin(canvas: &Canvas, effects: &[Effect]) -> Result<Option<usize>> {
    let mut previous = None;
    for effect in effects {
        previous = Some(match effect {
            Effect::Blur { sigma } => blur(*sigma, previous)?,
            Effect::DropShadow(shadow) => image_filters::drop_shadow(
                (shadow.offset[0], shadow.offset[1]),
                (shadow.sigma, shadow.sigma),
                color(&shadow.color),
                ColorSpace::new_srgb(),
                previous,
                None,
            )
            .context("create drop shadow")?,
            Effect::InnerShadow(shadow) => inner(shadow, previous)?,
        });
    }
    let Some(filter) = previous else {
        return Ok(None);
    };
    let mut brush = Paint::default();
    brush.set_image_filter(filter);

    let linear = ColorSpace::new_srgb_linear();
    let encoded = ColorSpace::new_srgb();
    let state = canvas.save_layer(
        &SaveLayerRec::default()
            .flags(SaveLayerFlags::F16_COLOR_TYPE)
            .color_space(&linear)
            .paint(&brush),
    );
    // Shape paints and child pictures assemble in encoded sRGB before the
    // filter's input is converted and its operations run in linear sRGB.
    canvas.save_layer(&SaveLayerRec::default().color_space(&encoded));
    Ok(Some(state))
}

fn blur(sigma: f32, input: Option<ImageFilter>) -> Result<ImageFilter> {
    image_filters::blur((sigma, sigma), None, input, None)
        .context("create transparent-edge Gaussian blur")
}

fn inner(shadow: &Shadow, input: Option<ImageFilter>) -> Result<ImageFilter> {
    let blurred = if shadow.sigma == 0. {
        input.clone()
    } else {
        Some(blur(shadow.sigma, input.clone())?)
    };
    let shifted = if shadow.offset == [0., 0.] {
        blurred
    } else {
        let [dx, dy] = shadow.offset;
        Some(image_filters::offset((dx, dy), blurred, None).context("offset inner shadow")?)
    };
    let Color4f { r, g, b, a } = color(&shadow.color);
    let tint = color_filters::matrix_row_major(
        &[
            0.,
            0.,
            0.,
            0.,
            to_linear(r),
            0.,
            0.,
            0.,
            0.,
            to_linear(g),
            0.,
            0.,
            0.,
            0.,
            to_linear(b),
            0.,
            0.,
            0.,
            -a,
            a,
        ],
        None,
    );
    let shade = image_filters::color_filter(tint, shifted, None)
        .context("tint the complement of the shifted source alpha")?;
    // Source-atop maps the tint to the prior image's alpha. Its
    // coverage is unchanged even for a fractional-alpha silhouette.
    image_filters::blend(BlendMode::SrcATop, input, shade, None).context("compose inner shadow")
}

fn to_linear(s: f32) -> f32 {
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

pub(super) fn box_shadow(canvas: &Canvas, paths: &Paths, cast: &BoxShadow) -> Result<()> {
    let shadow = &cast.shadow;
    let offset = (shadow.offset[0], shadow.offset[1]);
    let edge = paths.path(&cast.edge);
    let caster = cast.caster.as_ref().map(path);
    let mut coverage = Paint::default();
    coverage.set_color(Color::WHITE).set_anti_alias(true);
    let mut effect = Paint::default();
    let state = canvas.save_layer(&SaveLayerRec::default());
    let result = (|| -> Result<()> {
        if cast.inset {
            let mut tint = Paint::default();
            tint.set_color4f(color(&shadow.color), None)
                .set_anti_alias(true);
            canvas.draw_path(&edge, &tint);
            if let Some(caster) = caster {
                effect.set_blend_mode(BlendMode::DstOut);
                if shadow.sigma > 0. {
                    effect.set_image_filter(blur(shadow.sigma, None)?);
                }
                let cut = canvas.save_layer(&SaveLayerRec::default().paint(&effect));
                canvas.translate(offset);
                canvas.draw_path(&caster, &coverage);
                canvas.restore_to_count(cut);
            }
        } else if let Some(caster) = caster {
            let sigma = shadow.sigma;
            effect.set_image_filter(
                image_filters::drop_shadow_only(
                    offset,
                    (sigma, sigma),
                    color(&shadow.color),
                    ColorSpace::new_srgb(),
                    None,
                    None,
                )
                .context("create rectangle's outer shadow")?,
            );
            let cast = canvas.save_layer(&SaveLayerRec::default().paint(&effect));
            canvas.draw_path(&caster, &coverage);
            canvas.restore_to_count(cast);
            coverage.set_blend_mode(BlendMode::DstOut);
            canvas.draw_path(&edge, &coverage);
        }
        Ok(())
    })();
    canvas.restore_to_count(state);
    result
}
