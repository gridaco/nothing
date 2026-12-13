use super::{Element, PictureContext, elements};
use anyhow::{Context, Result, bail, ensure};
use n4_format::ncf::UnqualifiedAttributes;
use skia_safe::{
    AlphaType, BlendMode, Canvas, Color, ColorSpace, ColorType, Data, FilterMode, Image, ImageInfo,
    Matrix, Paint, Path, Rect, SamplingOptions, Shader, TileMode, canvas::SaveLayerRec, gradient,
    images,
};
use std::{
    hash::{Hash, Hasher},
    path::Path as FilePath,
};

mod mesh_png;

pub(super) struct Picture {
    pixels: Pixels,
    // Only projects holding this texture keep its source available for reuse.
    _source: Option<std::sync::Arc<mesh_png::Source>>,
}

#[derive(Clone)]
struct Pixels {
    size: [u32; 2],
    accepted: Data,
    image: Image,
}

impl Pixels {
    fn info(size: [u32; 2]) -> ImageInfo {
        ImageInfo::new(
            (size[0] as i32, size[1] as i32),
            ColorType::RGBA8888,
            AlphaType::Premul,
            ColorSpace::new_srgb(),
        )
    }

    fn new(size: [u32; 2], rgba: Vec<u8>) -> Result<Self> {
        let info = Self::info(size);
        // Equality and Skia share the immutable decoded allocation.
        let accepted = Data::new_with_owner(rgba);
        let image = images::raster_from_data(&info, accepted.clone(), info.min_row_bytes())
            .context("create NCF image paint")?;
        Ok(Self {
            size,
            accepted,
            image,
        })
    }
}

impl Picture {
    pub(super) fn open_mesh(path: &FilePath) -> Result<Self> {
        mesh_png::open(path).with_context(|| format!("read mesh PNG {}", path.display()))
    }

    pub(super) fn open(path: &FilePath) -> Result<Self> {
        crate::media::probe::check_regular_file(path)?;
        let raster = if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("svg"))
        {
            super::super::svg::paint_svg(path)?
        } else {
            super::super::image::paint_image(path)?
        };
        Ok(Self {
            pixels: Pixels::new(raster.size, raster.rgba)?,
            _source: None,
        })
    }

    fn cover(&self, bounds: Rect) -> Result<Shader> {
        let [w, h] = self.pixels.size.map(|n| n as f32);
        let scale = (bounds.width() / w).max(bounds.height() / h);
        let [x, y] = [
            bounds.left + (bounds.width() - w * scale) / 2.,
            bounds.top + (bounds.height() - h * scale) / 2.,
        ];
        self.shader(Some(&Matrix::scale_translate((scale, scale), (x, y))))
    }

    /// Mesh texture coordinates already refer to image pixels, so they use
    /// this same premultiplied image without the cover transform.
    pub(super) fn shader(&self, matrix: Option<&Matrix>) -> Result<Shader> {
        self.pixels
            .image
            .to_shader(
                (TileMode::Clamp, TileMode::Clamp),
                SamplingOptions::from(FilterMode::Linear),
                matrix,
            )
            .context("create NCF image shader")
    }
}

impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        self.pixels.size == other.pixels.size && self.pixels.accepted == other.pixels.accepted
    }
}

impl Eq for Picture {}

impl Hash for Picture {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.pixels.size.hash(state);
        self.pixels.accepted.as_bytes().hash(state);
    }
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
    let mut bottom = brush(ctx, first, paint_bounds)?;
    if paints.peek().is_none() {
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
        // Device bounds and sample limits are known only while drawing.
        // Only the mask belongs to the brush. Paint errors retain their owner.
        mark.draw(canvas).map_err(|error| {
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
    let bottom = brush(ctx, first, paint_bounds)?;
    let mut composite = Paint::default();
    composite.set_blend_mode(blend_mode(ctx, first)?);
    let state = canvas.save_layer(&SaveLayerRec::default().bounds(&bounds).paint(&composite));
    let result = (|| {
        canvas.draw_paint(&bottom);
        for node in paints {
            let mut upper = brush(ctx, node, paint_bounds)?;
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

fn brush(ctx: &PictureContext<'_>, paint: Element<'_, '_>, bounds: Rect) -> Result<Paint> {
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
            brush.set_shader(picture.cover(bounds)?);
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
