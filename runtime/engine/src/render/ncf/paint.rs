use super::{Element, elements, moment::PictureContext};
use anyhow::{Context, Result, bail, ensure};
use nothing_format::ncf::UnqualifiedAttributes;
use skia_safe::{BlendMode, Canvas, Color, Paint, Path, Rect, canvas::SaveLayerRec};

mod image;
mod ramp;
pub(super) use image::Picture;

#[cfg(test)]
thread_local! {
    pub(super) static TONAL_LAYERS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

enum Coverage<'a> {
    Path(&'a Path),
    Tone(&'a super::brush::ToneMark<'a>),
}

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
    layered(canvas, ctx, owner, Coverage::Path(coverage), paint_bounds)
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
    layered(canvas, ctx, owner, Coverage::Tone(mark), paint_bounds)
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

/// Assemble the paint stack once, then keep it through the coverage alpha.
fn layered(
    canvas: &Canvas,
    ctx: &PictureContext<'_>,
    owner: Element<'_, '_>,
    coverage: Coverage<'_>,
    paint_bounds: Rect,
) -> Result<()> {
    let mut paints = elements(owner)
        .filter(|p| p.has_tag_name("paint"))
        .peekable();
    let sample = |node| -> Result<_> {
        Ok((
            brush(canvas, ctx, node, paint_bounds)?,
            blend_mode(ctx, node)?,
        ))
    };
    let first = paints
        .next()
        .with_context(|| ctx.error(owner, "expected a paint child"))?;
    let (bottom, blend) = sample(first)?;
    let bounds = match coverage {
        Coverage::Path(path) => path.compute_tight_bounds().with_outset((1., 1.)),
        // A hidden rig still owes every sampled paint error. Scatter also
        // has a work limit that needs the device clip inside the layers.
        Coverage::Tone(mark) if ctx.layers.discarded && !mark.needs_device_checks() => {
            for node in paints {
                sample(node)?;
            }
            return Ok(());
        }
        Coverage::Tone(mark) => mark.bounds(),
    };
    let mut composite = Paint::default();
    composite.set_blend_mode(blend);
    #[cfg(feature = "skia-gpu")]
    let mut brushes = ctx.brushes.filter(|batch| batch.supports_parent(canvas));
    #[cfg(feature = "skia-gpu")]
    let solid = match coverage {
        Coverage::Tone(mark)
            if !ctx.layers.filtered
                && blend == BlendMode::SrcOver
                && paints.peek().is_none()
                && bottom.shader().is_none() =>
        {
            Some(mark)
        }
        _ => None,
    };
    #[cfg(feature = "skia-gpu")]
    if let Some(mark) = solid
        && mark.draw_solid(canvas, &mut brushes, &bottom)
    {
        return Ok(());
    }
    let state = canvas.save_layer(&SaveLayerRec::default().bounds(&bounds).paint(&composite));
    #[cfg(test)]
    if matches!(coverage, Coverage::Tone(_)) {
        TONAL_LAYERS.set(TONAL_LAYERS.get() + 1);
    }
    let result = (|| {
        #[cfg(feature = "skia-gpu")]
        let bottom = match (solid, brushes) {
            (Some(_), Some(batch)) => batch.first_solid(canvas, bottom),
            _ => bottom,
        };
        let mut inside = Paint::default();
        inside.set_blend_mode(BlendMode::DstIn);
        #[cfg(not(feature = "skia-gpu"))]
        let brushes = None;
        #[cfg(feature = "skia-gpu")]
        if let Some(mark) = solid
            && mark.apply_full_mask(canvas, &mut brushes, &bottom, &inside)
        {
            return Ok(());
        }
        canvas.draw_paint(&bottom);
        for node in paints {
            let (mut upper, mode) = sample(node)?;
            upper.set_blend_mode(mode);
            canvas.draw_paint(&upper);
        }
        // Coverage is drawn into a transparent layer once. Drawing a path
        // directly with DstIn would preserve destination outside the path.
        canvas.save_layer(&SaveLayerRec::default().bounds(&bounds).paint(&inside));
        match coverage {
            Coverage::Path(path) => {
                let mut white = Paint::default();
                white.set_color(Color::WHITE).set_anti_alias(true);
                canvas.draw_path(path, &white);
                Ok(())
            }
            Coverage::Tone(mark) => {
                #[cfg(test)]
                TONAL_LAYERS.set(TONAL_LAYERS.get() + 1);
                // Only mask errors belong to the brush.
                mark.draw_with(canvas, brushes).map_err(|error| {
                    ctx.error(
                        super::child(owner, "brush").unwrap_or(owner),
                        format!("{error:#}"),
                    )
                })
            }
        }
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
            gradient(canvas, ctx, node, &mut brush)
                .with_context(|| nothing_format::ncf::location(ctx.file.doc.path(), node))?;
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

fn gradient(
    _canvas: &Canvas,
    ctx: &PictureContext<'_>,
    node: Element<'_, '_>,
    brush: &mut Paint,
) -> Result<()> {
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
    let point =
        |x, y| -> Result<(f32, f32)> { Ok((ctx.required(node, x)?, ctx.required(node, y)?)) };
    let kind = ctx.string(node, "type", "")?;
    let geometry = match kind.as_str() {
        "linear" => {
            let (a, b) = (point("x1", "y1")?, point("x2", "y2")?);
            ensure!(a != b, "linear gradient endpoints must differ");
            ramp::Geometry::Linear(a, b)
        }
        "radial" => {
            let radius = ctx.required(node, "r")?;
            ensure!(radius > 0., "radial gradient radius must be positive");
            ramp::Geometry::Radial(point("cx", "cy")?, radius)
        }
        "sweep" => ramp::Geometry::Sweep(point("cx", "cy")?),
        "diamond" => {
            let radii = point("rx", "ry")?;
            ensure!(
                radii.0 > 0. && radii.1 > 0.,
                "diamond gradient radii must be positive"
            );
            ramp::Geometry::Diamond(point("cx", "cy")?, radii)
        }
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
            #[cfg(feature = "skia-gpu")]
            let graphite = _canvas.recorder().is_some();
            #[cfg(not(feature = "skia-gpu"))]
            let graphite = false;
            brush.set_shader(ramp::shader(geometry, &colors, &offsets, graphite)?);
        }
    }
    Ok(())
}
