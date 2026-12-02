//! Backdrop blur replaces pixels already painted in the current destination.
use super::{Element, PictureContext, child, draw_mask_layer};
use anyhow::{Context, Result};
use skia_safe::{
    AlphaType, BlendMode, Canvas, ClipOp, Color, Color4f, ColorSpace, ColorType, FilterMode,
    ImageInfo, Matrix, Paint, Path, Rect, RoundOut, Shader, TileMode,
    canvas::{SaveLayerFlags, SaveLayerRec},
    color_filters, image_filters, shaders,
};

pub(super) const SUPPORT_SIGMAS: f32 = 4.;

/// Keep the replacement layers open while the owner draws its ordinary source.
pub(super) fn begin(
    canvas: &Canvas,
    ctx: &PictureContext<'_>,
    adjustment: Element<'_, '_>,
    geometry: Option<&Path>,
    mask: Option<Element<'_, '_>>,
    opacity: f32,
) -> Result<bool> {
    let sigma = sigma(ctx, adjustment)?;
    if sigma == 0. || geometry.is_some_and(Path::is_empty) || canvas.is_clip_empty() {
        return Ok(false);
    }
    let mut replace = Paint::default();
    replace.set_blend_mode(BlendMode::Src);

    let mask_geometry = if let Some(mask) = mask.filter(|_| geometry.is_none())
        && ctx.string(mask, "type", "")? == "geometry"
    {
        let source = child(mask, "shape").context("geometry mask needs a shape")?;
        Some(super::geometry_path(ctx, source)?)
    } else {
        None
    };
    begin_replacement(canvas, ctx, mask, opacity)?;

    blur_geometry(
        canvas,
        geometry,
        geometry.or(mask_geometry.as_ref()),
        sigma,
        &replace,
    )?;
    Ok(true)
}

/// Draw against the original backdrop, then replace it through owner coverage.
pub(super) fn begin_replacement(
    canvas: &Canvas,
    ctx: &PictureContext<'_>,
    mask: Option<Element<'_, '_>>,
    opacity: f32,
) -> Result<()> {
    if let Some(mask) = mask {
        canvas.clip_shader(mask_shader(canvas, ctx, mask, opacity)?, None);
    } else if opacity < 1. {
        canvas.clip_shader(with_opacity(shaders::color(Color::WHITE), opacity)?, None);
    } else {
        return Ok(());
    }

    // Save an unweighted copy so the clip gates the restore exactly once.
    let mut replace = Paint::default();
    replace.set_blend_mode(BlendMode::Src);
    canvas.save_layer(
        &SaveLayerRec::default()
            .paint(&replace)
            .flags(SaveLayerFlags::INIT_WITH_PREVIOUS),
    );
    Ok(())
}

pub(super) fn sigma(ctx: &PictureContext<'_>, adjustment: Element<'_, '_>) -> Result<f32> {
    let blur = child(adjustment, "blur").context("backdrop-filter needs a blur")?;
    ctx.scalar(blur, "sigma", 0.)
}

fn blur_geometry(
    canvas: &Canvas,
    geometry: Option<&Path>,
    blur_region: Option<&Path>,
    sigma: f32,
    replace: &Paint,
) -> Result<()> {
    let filter = image_filters::blur((sigma, sigma), None, None, None)
        .context("create Gaussian backdrop blur")?;
    let linear = ColorSpace::new_srgb_linear();
    let state = canvas.save();
    if let Some(path) = blur_region {
        clip_blur_neighborhood(canvas, path, sigma);
    }
    // Work in linear light both for the Gaussian and for coverage at the
    // geometry edge. Return to the normal compositing space before drawing S.
    canvas.save_layer(
        &SaveLayerRec::default()
            .paint(replace)
            .flags(SaveLayerFlags::F16_COLOR_TYPE | SaveLayerFlags::INIT_WITH_PREVIOUS)
            .color_space(&linear),
    );
    canvas.save();
    if let Some(path) = geometry {
        canvas.clip_path(path, ClipOp::Intersect, true);
    }
    // Skia requests the Gaussian's input neighborhood from the previous device.
    // Only the restore is clipped by the panel geometry.
    canvas.save_layer(
        &SaveLayerRec::default()
            .paint(replace)
            .flags(SaveLayerFlags::F16_COLOR_TYPE)
            .color_space(&linear)
            .backdrop(&filter)
            .backdrop_tile_mode(TileMode::Clamp),
    );
    canvas.restore_to_count(state);
    Ok(())
}

fn clip_blur_neighborhood(canvas: &Canvas, path: &Path, sigma: f32) {
    let local = canvas.local_to_device();
    let support = SUPPORT_SIGMAS * sigma;
    let bounds = path.bounds().with_outset((support, support));
    let bounds = local.to_m33().map_rect(bounds).0.with_outset((4., 4.));
    if bounds.is_finite() {
        canvas.reset_matrix();
        let clip: Rect = bounds.round_out();
        canvas.clip_rect(clip, ClipOp::Intersect, false);
        canvas.set_matrix(&local);
    }
}

fn with_opacity(coverage: Shader, opacity: f32) -> Result<Shader> {
    if opacity == 1. {
        return Ok(coverage);
    }
    let scale = color_filters::blend_with_color_space(
        Color4f::new(1., 1., 1., opacity),
        None,
        BlendMode::DstIn,
    )
    .context("scale backdrop coverage")?;
    Ok(coverage.with_color_filter(scale))
}

fn mask_shader(
    canvas: &Canvas,
    ctx: &PictureContext<'_>,
    mask: Element<'_, '_>,
    opacity: f32,
) -> Result<Shader> {
    let bounds = canvas
        .device_clip_bounds()
        .context("backdrop mask has no viewport")?;
    let local = canvas.local_to_device_as_3x3();
    let to_local = local
        .invert()
        .context("backdrop mask transform is singular")?;
    let origin = (bounds.left as f32, bounds.top as f32);
    let coverage_to_local = Matrix::concat(&to_local, &Matrix::translate(origin));
    let info = ImageInfo::new(
        (bounds.width(), bounds.height()),
        ColorType::RGBA8888,
        AlphaType::Premul,
        ColorSpace::new_srgb(),
    );
    let mut surface = canvas
        .new_surface(&info, None)
        .context("allocate backdrop mask")?;
    let mask_canvas = surface.canvas();
    mask_canvas.clear(Color::TRANSPARENT);
    mask_canvas.translate((-origin.0, -origin.1));
    mask_canvas.concat(&local);
    draw_mask_layer(mask_canvas, ctx, mask, BlendMode::Src)?;
    let coverage = surface
        .image_snapshot()
        .to_shader(
            Some((TileMode::Decal, TileMode::Decal)),
            FilterMode::Nearest,
            &coverage_to_local,
        )
        .context("sample backdrop mask coverage")?;
    with_opacity(coverage, opacity)
}
