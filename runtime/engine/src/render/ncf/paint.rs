//! What fills a shape: colors, gradients and pictures.
use super::{Element, elements, moment::Moment};
use crate::render::skia;
use anyhow::{Context, Result, bail, ensure};
use nothing_format::ncf::UnqualifiedAttributes;
use nothing_picture::{Blend, Color, Fill, Gradient, Ink, Ramp, Stop};
use skia_safe::{BlendMode, Canvas, Paint, Rect, canvas::SaveLayerRec};

mod image;
pub(super) use image::StillImage;

#[cfg(test)]
thread_local! {
    pub(super) static TONAL_LAYERS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

const NOTHING: Color = Color {
    red: 0.,
    green: 0.,
    blue: 0.,
    alpha: 0.,
};

/// The coats of a fill or a stroke, from the lowest up. Images cover
/// `bounds`.
pub(super) fn inks(ctx: &Moment<'_>, owner: Element<'_, '_>, bounds: Rect) -> Result<Vec<Ink>> {
    let inks = elements(owner)
        .filter(|node| node.has_tag_name("paint"))
        .map(|paint| {
            Ok(Ink {
                fill: fill(ctx, paint, bounds)?,
                blend: blend(ctx, paint)?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    ensure!(
        !inks.is_empty(),
        "{}",
        ctx.error(owner, "expected a paint child")
    );
    Ok(inks)
}

fn blend(ctx: &Moment<'_>, paint: Element<'_, '_>) -> Result<Blend> {
    Ok(match ctx.string(paint, "blend-mode", "normal")?.as_str() {
        "normal" => Blend::Normal,
        "multiply" => Blend::Multiply,
        "screen" => Blend::Screen,
        name => bail!(
            "{}",
            ctx.error(paint, format!("unsupported paint blend mode {name}"))
        ),
    })
}

fn fill(ctx: &Moment<'_>, paint: Element<'_, '_>, bounds: Rect) -> Result<Fill> {
    let node = elements(paint)
        .find(|n| !n.has_tag_name("animate"))
        .with_context(|| ctx.error(paint, "expected a paint value"))?;
    Ok(match node.tag_name().name() {
        "solid" => Fill::Color(ctx.color(node, "color")?),
        "gradient" => gradient(ctx, node)
            .with_context(|| nothing_format::ncf::location(ctx.file.doc.path(), node))?,
        "image" if bounds.is_empty() => Fill::Color(NOTHING),
        "image" => {
            let href = node
                .unqualified_attribute("href")
                .with_context(|| ctx.error(node, "image needs href"))?;
            let image = ctx
                .file
                .images
                .get(href)
                .with_context(|| ctx.error(node, "missing prepared image paint"))?;
            ensure!(
                ctx.string(node, "preserveAspectRatio", "xMidYMid slice")? == "xMidYMid slice",
                "{}",
                ctx.error(node, "image requires xMidYMid slice")
            );
            let (pixels, place) = image
                .cover(bounds, ctx.to_pixels.to_m33().max_scale().max(1.))
                .with_context(|| ctx.error(node, format!("image {href:?}")))?;
            Fill::Image { pixels, place }
        }
        name => bail!("{}", ctx.error(node, format!("unsupported paint {name}"))),
    })
}

fn gradient(ctx: &Moment<'_>, node: Element<'_, '_>) -> Result<Fill> {
    let mut stops: Vec<Stop> = Vec::new();
    for stop in elements(node).filter(|n| n.has_tag_name("stop")) {
        let offset = ctx.required(stop, "offset")?;
        ensure!(
            (0. ..=1.).contains(&offset),
            "gradient offset must be in [0, 1]"
        );
        stops.push(Stop {
            at: offset.max(stops.last().map_or(0., |stop| stop.at)),
            color: ctx.color(stop, "stop-color")?,
        });
    }
    let point = |x, y| -> Result<[f32; 2]> { Ok([ctx.required(node, x)?, ctx.required(node, y)?]) };
    let kind = ctx.string(node, "type", "")?;
    let ramp = match kind.as_str() {
        "linear" => {
            let (from, to) = (point("x1", "y1")?, point("x2", "y2")?);
            ensure!(from != to, "linear gradient endpoints must differ");
            Ramp::Linear { from, to }
        }
        "radial" => {
            let radius = ctx.required(node, "r")?;
            ensure!(radius > 0., "radial gradient radius must be positive");
            Ramp::Radial {
                center: point("cx", "cy")?,
                radius,
            }
        }
        "sweep" => Ramp::Sweep {
            center: point("cx", "cy")?,
        },
        "diamond" => {
            let radii = point("rx", "ry")?;
            ensure!(
                radii.iter().all(|&radius| radius > 0.),
                "diamond gradient radii must be positive"
            );
            Ramp::Diamond {
                center: point("cx", "cy")?,
                radii,
            }
        }
        _ => bail!("unknown gradient type {kind}"),
    };
    Ok(match stops.as_slice() {
        [] => Fill::Color(NOTHING),
        [single] => Fill::Color(single.color),
        _ => Fill::Gradient(Gradient { ramp, stops }),
    })
}

/// Lay the paint stack of a stroke through a brushed mark of tonal artwork.
/// The stack is laid once in shape coordinates, as through a path.
pub(super) fn stack_toned(
    canvas: &Canvas,
    ctx: &Moment<'_>,
    owner: Element<'_, '_>,
    mark: &super::brush::ToneMark<'_>,
    paint_bounds: Rect,
) -> Result<()> {
    if mark.footprint().is_empty() {
        return Ok(());
    }
    let inks = inks(ctx, owner, paint_bounds)?;
    // Scatter also has a work limit that needs the device clip inside the layers.
    if ctx.layers.discarded && !mark.needs_device_checks() {
        return Ok(());
    }
    let (first, upper) = inks.split_first().context("a mark needs ink")?;
    let bottom = skia::paint(canvas, ctx.skia, first)?;
    let blend = skia::blend_mode(first.blend);
    let mut composite = Paint::default();
    composite.set_blend_mode(blend);
    #[cfg(feature = "skia-gpu")]
    let mut brushes = ctx.brushes.filter(|batch| batch.supports_parent(canvas));
    #[cfg(feature = "skia-gpu")]
    let solid = !ctx.layers.filtered
        && blend == BlendMode::SrcOver
        && upper.is_empty()
        && bottom.shader().is_none();
    #[cfg(feature = "skia-gpu")]
    if solid && mark.draw_solid(canvas, &mut brushes, &bottom) {
        return Ok(());
    }
    let bounds = mark.bounds();
    let state = canvas.save_layer(&SaveLayerRec::default().bounds(&bounds).paint(&composite));
    #[cfg(test)]
    TONAL_LAYERS.set(TONAL_LAYERS.get() + 1);
    let result = (|| {
        #[cfg(feature = "skia-gpu")]
        let bottom = match brushes.filter(|_| solid) {
            Some(batch) => batch.first_solid(canvas, bottom),
            None => bottom,
        };
        let mut inside = Paint::default();
        inside.set_blend_mode(BlendMode::DstIn);
        #[cfg(not(feature = "skia-gpu"))]
        let brushes = None;
        #[cfg(feature = "skia-gpu")]
        if solid && mark.apply_full_mask(canvas, &mut brushes, &bottom, &inside) {
            return Ok(());
        }
        canvas.draw_paint(&bottom);
        for ink in upper {
            let mut upper = skia::paint(canvas, ctx.skia, ink)?;
            upper.set_blend_mode(skia::blend_mode(ink.blend));
            canvas.draw_paint(&upper);
        }
        canvas.save_layer(&SaveLayerRec::default().bounds(&bounds).paint(&inside));
        #[cfg(test)]
        TONAL_LAYERS.set(TONAL_LAYERS.get() + 1);
        // Only mask errors belong to the brush.
        mark.draw_with(canvas, brushes).map_err(|error| {
            ctx.error(
                super::child(owner, "brush").unwrap_or(owner),
                format!("{error:#}"),
            )
        })
    })();
    canvas.restore_to_count(state);
    result
}
