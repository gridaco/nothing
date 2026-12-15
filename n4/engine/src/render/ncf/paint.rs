use super::{Element, PictureContext, elements};
use anyhow::{Context, Result, bail, ensure};
use n4_format::ncf::UnqualifiedAttributes;
use skia_safe::{
    BlendMode, Canvas, Color, Paint, Path, Rect, TileMode, canvas::SaveLayerRec, gradient,
};

mod image;
pub(super) use image::Picture;

pub(super) fn stack(
    canvas: &Canvas,
    ctx: &PictureContext<'_>,
    owner: Element<'_, '_>,
    coverage: &Path,
    paint_bounds: Rect,
) -> Result<()> {
    if coverage.is_empty() {
        return Ok(());
    }
    let mut paints = elements(owner)
        .filter(|p| p.has_tag_name("paint"))
        .peekable();
    let first = paints
        .next()
        .with_context(|| ctx.error(owner, "expected a paint child"))?;
    if paints.peek().is_none() {
        let mut bottom = brush(canvas, ctx, first, paint_bounds)?;
        bottom.set_blend_mode(blend_mode(ctx, first)?);
        canvas.draw_path(coverage, &bottom);
        return Ok(());
    }
    let bounds = coverage.compute_tight_bounds().with_outset((1., 1.));
    layered(canvas, ctx, owner, bounds, paint_bounds, |canvas| {
        let mut white = Paint::default();
        white.set_color(Color::WHITE).set_anti_alias(true);
        canvas.draw_path(coverage, &white);
        Ok(())
    })
}

/// Lay the paint stack of a stroke through a brushed mark of tonal artwork.
/// The stack is laid once in shape coordinates, as through a path.
pub(super) fn stack_toned(
    canvas: &Canvas,
    ctx: &PictureContext<'_>,
    owner: Element<'_, '_>,
    mark: &super::brush::ToneMark<'_>,
    paint_bounds: Rect,
) -> Result<()> {
    if mark.footprint().is_empty() {
        return Ok(());
    }
    layered(canvas, ctx, owner, mark.bounds(), paint_bounds, |canvas| {
        // Fitting and paint sampling have already run, even for a hidden
        // rig. Only scatter has a further work limit at the device clip.
        if ctx.discarded && !mark.needs_device_checks() {
            return Ok(());
        }
        // Device bounds and sample limits are known only while drawing.
        // Only the mask belongs to the brush. Paint errors retain their owner.
        mark.draw_with(canvas, ctx.brushes).map_err(|error| {
            ctx.error(
                super::child(owner, "brush").unwrap_or(owner),
                format!("{error:#}"),
            )
        })
    })
}

fn blend_mode(ctx: &PictureContext<'_>, paint: Element<'_, '_>) -> Result<BlendMode> {
    Ok(match ctx.string(paint, "blend-mode", "normal")?.as_str() {
        "normal" => BlendMode::SrcOver,
        "multiply" => BlendMode::Multiply,
        "screen" => BlendMode::Screen,
        name => bail!(
            "{}",
            ctx.error(paint, format!("unsupported paint blend mode {name}"))
        ),
    })
}

/// Assemble the whole paint stack in a layer over `bounds`, then keep it
/// where `cover` draws alpha.
fn layered(
    canvas: &Canvas,
    ctx: &PictureContext<'_>,
    owner: Element<'_, '_>,
    bounds: Rect,
    paint_bounds: Rect,
    cover: impl FnOnce(&Canvas) -> Result<()>,
) -> Result<()> {
    let mut paints = elements(owner).filter(|p| p.has_tag_name("paint"));
    let first = paints
        .next()
        .with_context(|| ctx.error(owner, "expected a paint child"))?;
    let bottom = brush(canvas, ctx, first, paint_bounds)?;
    let mut composite = Paint::default();
    composite.set_blend_mode(blend_mode(ctx, first)?);
    let state = canvas.save_layer(&SaveLayerRec::default().bounds(&bounds).paint(&composite));
    let result = (|| {
        canvas.draw_paint(&bottom);
        for node in paints {
            let mut upper = brush(canvas, ctx, node, paint_bounds)?;
            upper.set_blend_mode(blend_mode(ctx, node)?);
            canvas.draw_paint(&upper);
        }
        // Coverage is drawn into a transparent layer once. Drawing a path
        // directly with DstIn would preserve destination outside the path.
        let mut inside = Paint::default();
        inside.set_blend_mode(BlendMode::DstIn);
        canvas.save_layer(&SaveLayerRec::default().bounds(&bounds).paint(&inside));
        cover(canvas)
    })();
    canvas.restore_to_count(state);
    result
}

fn brush(
    canvas: &Canvas,
    ctx: &PictureContext<'_>,
    paint: Element<'_, '_>,
    bounds: Rect,
) -> Result<Paint> {
    let node = elements(paint)
        .find(|n| !n.has_tag_name("animate"))
        .with_context(|| ctx.error(paint, "expected a paint value"))?;
    let mut brush = Paint::default();
    brush.set_anti_alias(true);
    match node.tag_name().name() {
        "solid" => {
            brush.set_color4f(ctx.color(node, "color")?, None);
        }
        "gradient" => {
            gradient(ctx, node, &mut brush)
                .with_context(|| super::ncf::location(ctx.file.doc.path(), node))?;
        }
        "image" if bounds.is_empty() => {
            brush.set_color(Color::TRANSPARENT);
        }
        "image" => {
            let href = node
                .unqualified_attribute("href")
                .with_context(|| ctx.error(node, "image needs href"))?;
            let picture = ctx
                .file
                .images
                .get(href)
                .with_context(|| ctx.error(node, "missing prepared image paint"))?;
            ensure!(
                ctx.string(node, "preserveAspectRatio", "xMidYMid slice")? == "xMidYMid slice",
                "{}",
                ctx.error(node, "image requires xMidYMid slice")
            );
            brush.set_shader(
                picture
                    .cover(bounds, canvas.local_to_device_as_3x3().max_scale().max(1.))
                    .with_context(|| ctx.error(node, format!("image {href:?}")))?,
            );
        }
        name => bail!("{}", ctx.error(node, format!("unsupported paint {name}"))),
    }
    Ok(brush)
}

fn gradient(ctx: &PictureContext<'_>, node: Element<'_, '_>, brush: &mut Paint) -> Result<()> {
    let mut offsets = Vec::new();
    let mut colors = Vec::new();
    for stop in elements(node).filter(|n| n.has_tag_name("stop")) {
        let offset = ctx.required(stop, "offset")?;
        ensure!(
            (0. ..=1.).contains(&offset),
            "gradient offset must be in [0, 1]"
        );
        offsets.push(offset.max(*offsets.last().unwrap_or(&0.)));
        colors.push(ctx.color(stop, "stop-color")?);
    }
    let stops = gradient::Colors::new(&colors, Some(&offsets), TileMode::Clamp, None);
    let gradient = gradient::Gradient::new(stops, gradient::Interpolation::default());
    let point =
        |x, y| -> Result<(f32, f32)> { Ok((ctx.required(node, x)?, ctx.required(node, y)?)) };
    let kind = ctx.string(node, "type", "")?;
    let shader = match kind.as_str() {
        "linear" => {
            let (a, b) = (point("x1", "y1")?, point("x2", "y2")?);
            ensure!(a != b, "linear gradient endpoints must differ");
            gradient::shaders::linear_gradient((a, b), &gradient, None)
        }
        "radial" => {
            let radius = ctx.required(node, "r")?;
            ensure!(radius > 0., "radial gradient radius must be positive");
            gradient::shaders::radial_gradient((point("cx", "cy")?, radius), &gradient, None)
        }
        "sweep" => {
            gradient::shaders::sweep_gradient(point("cx", "cy")?, (0., 360.), &gradient, None)
        }
        "diamond" => bail!("diamond gradients are outside the first N4 NCF profile"),
        _ => bail!("unknown gradient type {kind}"),
    };
    match colors.as_slice() {
        [] => {
            brush.set_color(Color::TRANSPARENT);
        }
        &[single] => {
            brush.set_color4f(single, None);
        }
        _ => {
            brush.set_shader(shader.context("could not form gradient")?);
        }
    }
    Ok(())
}
