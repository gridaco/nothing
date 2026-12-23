//! Sample one scene at one moment and draw it.
use super::{
    BrushBatch, Element, Scene, attach, backdrop, child, elements,
    file::{SceneFile, can_sample_without_pixels},
    filter, finite_scalar, fonts, geometry, is_drawable,
    moment::{DrawableScope, LayerState, Moment},
    outline::Region,
    paint,
    patch::ArtworkPatch,
    place::transform,
    rig, space, view_rect,
};
use crate::{
    MAX_SURFACE_DIMENSION,
    graphics::{Raster, SampleTime},
    media::VideoReader,
    project::FrameRate,
    render::{
        path::rasterize_in,
        skia,
        skia_gpu::{SkiaGpu, Texture},
    },
    render_snapshot::RenderViewport,
};
use anyhow::{Context, Result, bail, ensure};
use nothing_format::ncf::{self, ExactTime, Sample, UnqualifiedAttributes};
use nothing_picture::Color;
use roxmltree::Node;
use skia_safe::{
    BlendMode, Canvas, ClipOp, Color4f, ColorSpace, Image, M44, Paint, Path, Rect,
    canvas::SaveLayerRec, luma_color_filter,
};
use std::{cell::RefCell, ops::Range, rc::Rc};

impl Scene {
    pub(in crate::render) fn paint_frame(
        &self,
        viewport: impl Into<RenderViewport>,
        time: SampleTime,
        fps: FrameRate,
        scale_to_output: bool,
        reader: &RefCell<VideoReader>,
        pose: Option<&ArtworkPatch>,
    ) -> Result<Raster> {
        let (size, draw) = self.frame_drawing(
            viewport.into(),
            time,
            fps,
            scale_to_output,
            reader,
            0..usize::MAX,
            pose,
        )?;
        rasterize_in(size, [0; 2], Some(ColorSpace::new_srgb()), |canvas| {
            draw(canvas, None)
        })
    }

    pub(in crate::render) fn paint_frame_on(
        &self,
        skia: &mut SkiaGpu,
        viewport: RenderViewport,
        time: SampleTime,
        fps: FrameRate,
        scale_to_output: bool,
        reader: &RefCell<VideoReader>,
        prefix: Option<(usize, &Image)>,
        pose: Option<&ArtworkPatch>,
    ) -> Result<Texture> {
        let start = prefix.map_or(0, |(count, _)| count);
        let (size, draw) = self.frame_drawing(
            viewport,
            time,
            fps,
            scale_to_output,
            reader,
            start..usize::MAX,
            pose,
        )?;
        skia.paint_srgb(size, [0; 2], |canvas, brushes| {
            if let Some((_, prefix)) = prefix {
                canvas.draw_image(prefix, (0., 0.), None);
            }
            draw(canvas, Some(brushes))
        })
    }

    pub(in crate::render) fn paint_prefix_on(
        &self,
        skia: &mut SkiaGpu,
        viewport: RenderViewport,
        scale_to_output: bool,
        reader: &RefCell<VideoReader>,
        count: usize,
        held: Option<(SampleTime, FrameRate)>,
    ) -> Result<Image> {
        let (time, fps) = held.unwrap_or((SampleTime::at(0, None, 0), FrameRate(1, 1)));
        let (size, draw) =
            self.frame_drawing(viewport, time, fps, scale_to_output, reader, 0..count, None)?;
        skia.paint_image_srgb(size, |canvas, brushes| draw(canvas, Some(brushes)))
    }

    pub(in crate::render) fn frame_drawing<'a>(
        &'a self,
        viewport: RenderViewport,
        time: SampleTime,
        fps: FrameRate,
        scale_to_output: bool,
        reader: &'a RefCell<VideoReader>,
        drawables: Range<usize>,
        pose: Option<&'a ArtworkPatch>,
    ) -> Result<(
        [u32; 2],
        impl FnOnce(&Canvas, Option<&BrushBatch<'_>>) -> Result<()> + 'a,
    )> {
        let time = time.exact_seconds(fps);
        let inherited = viewport.authored.map(f64::from);
        let authored = self.file.viewport.unwrap_or(inherited);
        let size = if scale_to_output {
            viewport.raster.size
        } else {
            let scale = viewport.raster.scale(viewport.authored);
            let extent = if viewport.raster.fit {
                let scaled: [f64; 2] = std::array::from_fn(|axis| authored[axis] * scale[axis]);
                // A placed scene may extend past its enclosing output. Keep
                // its complete independent raster within the device limit.
                let reduction =
                    (scaled[0].max(scaled[1]) / f64::from(MAX_SURFACE_DIMENSION)).max(1.);
                scaled.map(|side| (side / reduction).round().max(1.))
            } else {
                authored.map(f64::ceil)
            };
            ensure!(
                extent
                    .iter()
                    .all(|&n| n <= f64::from(MAX_SURFACE_DIMENSION)),
                "{}: NCF canvas exceeds native surface limits",
                self.file.doc.path().display(),
            );
            extent.map(|n| n as u32)
        };
        Ok((
            size,
            move |canvas: &Canvas, brushes: Option<&BrushBatch<'_>>| {
                if viewport.raster.fit
                    || (scale_to_output && size != authored.map(|n| n.ceil() as u32))
                {
                    let scale = std::array::from_fn::<_, 2, _>(|axis| {
                        (f64::from(size[axis]) / authored[axis]) as f32
                    });
                    ensure!(
                        scale.into_iter().all(f32::is_finite),
                        "viewport scale exceeds the native transform range"
                    );
                    canvas.scale((scale[0], scale[1]));
                }
                let picture = draw_scene(
                    canvas,
                    brushes,
                    &self.file,
                    &self.fonts,
                    &time,
                    authored,
                    reader,
                    drawables,
                    (&self.inputs, None),
                    pose,
                    LayerState::default(),
                );
                picture.and(self.fonts.check_frozen_fallbacks())
            },
        ))
    }
}

fn draw_scene(
    canvas: &Canvas,
    brushes: Option<&BrushBatch<'_>>,
    file: &SceneFile,
    fonts: &fonts::FontEnvironment,
    time: &ExactTime,
    viewport: [f64; 2],
    reader: &RefCell<VideoReader>,
    drawables: Range<usize>,
    (inputs, saved): (&[String], Option<&str>),
    pose: Option<&ArtworkPatch>,
    layers: LayerState,
) -> Result<()> {
    let xml = file.xml();
    let frame = file
        .rig
        .as_ref()
        .map(|rig| rig.frame(xml, inputs, saved))
        .transpose()?;
    let root = xml.root_element();
    let bounds = view_rect(viewport)?;
    let host = attach::Host::scene(bounds);
    let kept = skia::Kept::default();
    #[cfg(feature = "skia-gpu")]
    let kept = brushes.map_or(&kept, |batch| &batch.cache.skia);
    #[cfg(not(feature = "skia-gpu"))]
    let kept = &kept;
    let ctx = Moment {
        skia: kept,
        to_pixels: &M44::new_identity(),
        brushes,
        layers,
        file,
        fonts,
        sample: Sample {
            time: Some(time),
            rate: file.rate.as_ref(),
        },
        viewport,
        host: &host,
        reader: Some(reader),
        rig: frame.as_ref(),
        inputs,
        pose,
    };
    let state = canvas.save();
    let result = (|| {
        canvas.clip_rect(bounds, ClipOp::Intersect, true);
        if file.spatial {
            ensure!(
                drawables == (0..usize::MAX),
                "a spatial scene needs all of its planes"
            );
            return space::draw(canvas, &ctx, root);
        }
        if drawables.start == 0 {
            let background = ctx.color(root, "background")?;
            if background.alpha > 0. {
                let mut brush = Paint::default();
                let Color {
                    red,
                    green,
                    blue,
                    alpha,
                } = background;
                brush.set_color4f(Color4f::new(red, green, blue, alpha), None);
                canvas.draw_rect(bounds, &brush);
            }
        }
        canvas.concat(&ctx.camera_view(root)?);
        if ctx.rig.is_some() {
            ensure!(
                drawables == (0..usize::MAX),
                "rig order requires a complete paint scope"
            );
            return draw_children(canvas, &ctx, root);
        }
        for child in elements(root)
            .filter(|&node| is_drawable(node))
            .skip(drawables.start)
            .take(drawables.len())
        {
            draw_owner(canvas, &ctx, child)?;
        }
        Ok(())
    })();
    canvas.restore_to_count(state);
    result
}

fn draw_reference(
    canvas: &Canvas,
    file: &SceneFile,
    placement: Node,
    ctx: &Moment<'_>,
    time: &ExactTime,
    reader: &RefCell<VideoReader>,
) -> Result<()> {
    let viewport = file.viewport.unwrap_or(ctx.viewport);
    let draw = |canvas| {
        draw_scene(
            canvas,
            ctx.brushes,
            file,
            ctx.fonts,
            time,
            viewport,
            reader,
            0..usize::MAX,
            (ctx.inputs, ncf::motion::Sample::saved_inputs(placement)),
            ctx.pose,
            ctx.layers,
        )
    };
    // The spatial branch already produces one isolated viewport picture.
    if file.spatial || !file.reads_backdrop {
        return draw(canvas);
    }

    // Evaluate a backdrop-reading scene inside its own viewport. A parent's
    // clip or the bounding box of a rotated placement is not its sampling edge.
    let bounds = view_rect(viewport)?;
    let transform = canvas.local_to_device_as_3x3();
    let scale = [(1., 0.), (0., 1.)].map(|axis| transform.map_vector(axis).length());
    let size = std::array::from_fn::<_, 2, _>(|axis| {
        (viewport[axis] * f64::from(scale[axis]))
            .ceil()
            .clamp(1., f64::from(MAX_SURFACE_DIMENSION)) as i32
    });
    let info = skia_safe::ImageInfo::new(
        (size[0], size[1]),
        skia_safe::ColorType::RGBA8888,
        skia_safe::AlphaType::Premul,
        ColorSpace::new_srgb(),
    );
    let mut surface = canvas
        .new_surface(&info, None)
        .context("allocate referenced backdrop scope")?;
    let target = surface.canvas();
    target.clear(skia_safe::Color::TRANSPARENT);
    target.scale((
        size[0] as f32 / bounds.width(),
        size[1] as f32 / bounds.height(),
    ));
    draw(target)?;
    let mut brush = Paint::default();
    brush.set_anti_alias(true);
    canvas.draw_image_rect_with_sampling_options(
        surface.image_snapshot(),
        None,
        bounds,
        skia_safe::FilterMode::Linear,
        &brush,
    );
    Ok(())
}

#[cfg(test)]
thread_local! {
    pub(super) static EMPTY_GROUP_CLIPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(super) fn draw_children(
    canvas: &Canvas,
    ctx: &Moment<'_>,
    node: Element<'_, '_>,
) -> Result<()> {
    if ctx.rig.is_some() {
        let mut pending = Vec::new();
        rig::schedule(ctx, node, &DrawableScope::default(), &mut pending)?;
        return draw_steps(canvas, ctx, pending);
    }
    for element in elements(node).filter(|&n| is_drawable(n)) {
        draw_owner(canvas, ctx, element)?;
    }
    Ok(())
}

pub(super) struct SampledOwner<'a, 'input> {
    node: Element<'a, 'input>,
    state: usize,
    sample: Option<ExactTime>,
    geometry: Option<(Element<'a, 'input>, geometry::Geometry<'a, 'input>)>,
    blend: BlendMode,
    pass_through: bool,
    opacity: f32,
    sigma: Option<f32>,
}

pub(super) enum Draw<'a, 'input> {
    Member(Element<'a, 'input>, Element<'a, 'input>),
    Resume(SampledOwner<'a, 'input>),
    Owner(Element<'a, 'input>),
    Shape(
        Element<'a, 'input>,
        Element<'a, 'input>,
        geometry::Geometry<'a, 'input>,
    ),
    Restore(usize),
    Finish {
        state: usize,
        filter: Option<usize>,
        clip: Option<Element<'a, 'input>>,
        mask: Option<Element<'a, 'input>>,
    },
}

pub(super) fn draw_owner(canvas: &Canvas, root: &Moment<'_>, node: Element<'_, '_>) -> Result<()> {
    draw_steps(
        canvas,
        root,
        vec![(Draw::Owner(node), DrawableScope::default())],
    )
}

fn draw_steps<'a, 'input>(
    canvas: &Canvas,
    root: &Moment<'_>,
    mut pending: Vec<(Draw<'a, 'input>, DrawableScope)>,
) -> Result<()> {
    // Finish each owner's filter and mask only after its children have painted.
    let destination = canvas;
    let initial = destination.save_count();
    let mut masks = Vec::<backdrop::MaskSurface>::new();
    while let Some((step, scope)) = pending.pop() {
        let ctx = &scope.context(root);
        let painted = if matches!(step, Draw::Resume(_)) {
            Some(masks.pop().expect("pending backdrop mask"))
        } else {
            None
        };
        let canvas = masks
            .last_mut()
            .map_or(destination, backdrop::MaskSurface::canvas);
        let result = match step {
            Draw::Member(member, parent) => {
                rig::enter(canvas, ctx, member, parent, &scope, &mut pending)
            }
            Draw::Owner(owner) => begin_owner(canvas, ctx, owner, &scope, &mut pending)
                .map(|surface| masks.extend(surface))
                .with_context(|| ncf::location(root.file.doc.path(), owner)),
            Draw::Resume(owner) => {
                let node = owner.node;
                paint_owner(canvas, ctx, owner, scope.clone(), painted, &mut pending)
                    .with_context(|| ncf::location(root.file.doc.path(), node))
            }
            Draw::Shape(shape, element, geometry) => {
                draw_shape(canvas, ctx, shape, element, &geometry)
                    .with_context(|| ncf::location(root.file.doc.path(), shape))
            }
            Draw::Restore(state) => {
                canvas.restore_to_count(state);
                Ok(())
            }
            Draw::Finish {
                state,
                filter,
                clip,
                mask,
            } => {
                if let Some(filter) = filter {
                    canvas.restore_to_count(filter);
                }
                if let Some(clip) = clip
                    && let Err(error) =
                        rig::clip(ctx, clip).and_then(|clip| skia::clip(canvas, ctx.skia, &clip))
                {
                    destination.restore_to_count(initial);
                    return Err(error);
                }
                if let Some(mask) = mask {
                    begin_mask_layer(canvas, ctx, mask, BlendMode::DstIn, None)
                        .with_context(|| ncf::location(root.file.doc.path(), mask))
                        .map(|source| {
                            if let Some(source) = source {
                                // An alpha or luminance source can itself own a mask.
                                pending.push((Draw::Restore(state), DrawableScope::default()));
                                pending.push((Draw::Owner(source), scope));
                            } else {
                                canvas.restore_to_count(state);
                            }
                        })
                } else {
                    canvas.restore_to_count(state);
                    Ok(())
                }
            }
        };
        if let Err(error) = result {
            destination.restore_to_count(initial);
            return Err(error);
        }
    }
    Ok(())
}

fn begin_owner<'a, 'input>(
    canvas: &Canvas,
    ctx: &Moment<'_>,
    node: Element<'a, 'input>,
    scope: &DrawableScope,
    pending: &mut Vec<(Draw<'a, 'input>, DrawableScope)>,
) -> Result<Option<backdrop::MaskSurface>> {
    let name = node.tag_name().name();
    if name == "mesh" {
        rig::paint_mesh(canvas, ctx, node, false)?;
        return Ok(None);
    }
    let sample = if name == "sequence" {
        let Some(source) = ctx.placement_time(node)? else {
            return Ok(None);
        };
        Some(source)
    } else {
        None
    };
    let Some(matrix) = transform(ctx, node)? else {
        return Ok(None);
    };
    let opacity = ctx.scalar(node, "opacity", 1.)?;
    ensure!(
        (0. ..=1.).contains(&opacity),
        "{}",
        ctx.error(node, "opacity must be in [0, 1]")
    );
    // A hidden rig can still reach an open bound on this sample. Evaluate
    // the subtree and let the ordinary compositing step discard its pixels.
    if opacity == 0. && ctx.rig.is_none() {
        return Ok(None);
    }
    let opacity = if name == "group"
        && let Some(sample) = ctx.motion()
    {
        opacity
            * finite_scalar(
                sample
                    .pose_opacity(node)
                    .map_err(|e| ctx.motion_error(node, e))?,
            )?
    } else {
        opacity
    };
    let state = canvas.save();
    canvas.concat(&matrix);
    let mask = child(node, "mask");
    let geometry = if name == "shape" {
        let node = geometry::element(node)?;
        Some((
            node,
            geometry::resolve(ctx, node, true)
                .with_context(|| ncf::location(ctx.file.doc.path(), node))?,
        ))
    } else {
        None
    };
    let host = geometry
        .as_ref()
        .map(|(_, g)| Rc::new(attach::Host::shape(g)));
    let local_ctx = host.as_ref().map(|host| ctx.with_host(host));
    let ctx = local_ctx.as_ref().unwrap_or(ctx);
    let source_filter = child(node, "filter");
    let default = if name == "group" {
        "pass-through"
    } else {
        "normal"
    };
    let (blend, pass_through) = match ctx.string(node, "blend-mode", default)?.as_str() {
        "normal" => (BlendMode::SrcOver, false),
        "multiply" => (BlendMode::Multiply, false),
        "screen" => (BlendMode::Screen, false),
        "pass-through" => (
            BlendMode::SrcOver,
            !source_filter.is_some_and(|filter| elements(filter).next().is_some()),
        ),
        mode => bail!(
            "{}",
            ctx.error(node, format!("unsupported drawable blend mode {mode}"))
        ),
    };
    let backdrop_filter = child(node, "backdrop-filter");
    // Collapsed rig branches still sample their descendants, but a backdrop
    // mask needs a device extent and an inverse transform. Use an ordinary
    // isolated mask when there is no visible backdrop to replace.
    let collapsed_mask = ctx.rig.is_some()
        && (mask.is_some() || child(node, "clip").is_some())
        && (pass_through || backdrop_filter.is_some())
        && (canvas.is_clip_empty() || canvas.local_to_device_as_3x3().invert().is_none());
    let pass_through = pass_through && !collapsed_mask;
    if blend == BlendMode::SrcOver
        && opacity == 1.
        && mask.is_none()
        && source_filter.is_none()
        && backdrop_filter.is_none()
        && let Some((element, geometry)) = &geometry
        && !element.has_tag_name("text")
        && let Some(stack) = child(node, "fill").or_else(|| child(node, "stroke"))
        && elements(node)
            .all(|item| item == *element || item == stack || item.has_tag_name("animate"))
    {
        let mut paints = elements(stack).filter(|paint| paint.has_tag_name("paint"));
        if let Some(paint) = paints.next()
            && paints.next().is_none()
            && ctx.string(paint, "blend-mode", "normal")? == "normal"
        {
            // A single source-over draw needs no isolated layer.
            if stack.has_tag_name("stroke") {
                draw_stroke(canvas, ctx, stack, geometry)
            } else {
                fill(canvas, ctx, stack, &geometry.region, geometry.paint_bounds)
            }?;
            canvas.restore_to_count(state);
            return Ok(None);
        }
    }
    let sigma = backdrop_filter
        .map(|filter| {
            backdrop::active_sigma(
                canvas,
                ctx,
                filter,
                geometry.as_ref().map(|(_, g)| &g.region.path),
            )
        })
        .transpose()?
        .flatten()
        .filter(|_| !collapsed_mask);
    let mut inner = scope.clone();
    inner.layers.discarded |= opacity == 0.;
    if let Some(host) = &host {
        inner.host = Some(Rc::clone(host));
    }
    let owner = SampledOwner {
        node,
        state,
        sample,
        geometry,
        blend,
        pass_through,
        opacity,
        sigma,
    };
    if (sigma.is_some() || pass_through)
        && let Some(mask) = mask
        && ctx.string(mask, "type", "")? != "geometry"
    {
        // A backdrop needs the painted coverage before drawing its source.
        // Resume on the enclosing canvas once the mask's own layers finish.
        let mut surface = backdrop::MaskSurface::new(canvas, None)?;
        let source = begin_mask_layer(surface.canvas(), ctx, mask, BlendMode::Src, None)?
            .context("expected a painted mask")?;
        pending.push((Draw::Resume(owner), inner.clone()));
        pending.push((Draw::Owner(source), inner));
        return Ok(Some(surface));
    }
    paint_owner(canvas, ctx, owner, inner, None, pending)?;
    Ok(None)
}

fn paint_owner<'a, 'input>(
    canvas: &Canvas,
    ctx: &Moment<'_>,
    owner: SampledOwner<'a, 'input>,
    mut inner: DrawableScope,
    painted: Option<backdrop::MaskSurface>,
    pending: &mut Vec<(Draw<'a, 'input>, DrawableScope)>,
) -> Result<()> {
    let SampledOwner {
        node,
        state,
        sample,
        geometry,
        blend,
        pass_through,
        opacity,
        sigma,
    } = owner;
    let mask = child(node, "mask");
    let source_filter = child(node, "filter");
    let clip = child(node, "clip");
    let has_backdrop = sigma.is_some();
    if let Some(sigma) = sigma {
        backdrop::begin(
            canvas,
            ctx,
            sigma,
            geometry.as_ref().map(|(_, g)| &g.region.path),
            node,
            opacity,
            painted,
        )?;
    } else if let Some(painted) = painted {
        painted.apply(canvas, ctx, clip, opacity)?;
    } else if pass_through {
        backdrop::begin_group_replacement(canvas, ctx, node, mask, opacity)?;
        // Preserve the replacement layer's own clip, transform and restore.
        // Only work inside it is invisible.
        if opacity == 0.
            && node.has_tag_name("group")
            && !ctx.layers.discarded
            && !ctx.layers.filtered
            && (ctx.file.clip_independent || can_sample_without_pixels(node, &ctx.file.references))
        {
            canvas.clip_rect(Rect::default(), ClipOp::Intersect, false);
            #[cfg(test)]
            EMPTY_GROUP_CLIPS.set(EMPTY_GROUP_CLIPS.get() + 1);
        }
    }
    if !pass_through {
        let source_opacity = if has_backdrop { 1. } else { opacity };
        if blend == BlendMode::SrcOver {
            canvas.save_layer_alpha_f(None, source_opacity);
        } else {
            let mut composite = Paint::default();
            composite.set_blend_mode(blend).set_alpha_f(source_opacity);
            canvas.save_layer(&SaveLayerRec::default().paint(&composite));
        }
    }
    let filter = source_filter
        .map(|filter| skia::effects(canvas, &filter::effects(ctx, filter)?))
        .transpose()?
        .flatten();
    inner.layers.filtered |= filter.is_some();
    pending.push((
        Draw::Finish {
            state,
            filter,
            // Backdrop and pass-through replacements apply both coverages
            // once on restore, including for an isolated source over a blur.
            clip: clip.filter(|_| !has_backdrop && !pass_through),
            mask: mask.filter(|_| !has_backdrop && !pass_through),
        },
        inner.clone(),
    ));
    if let Some((element, geometry)) = geometry {
        // Attachment order is defined by the geometry's position in the XML.
        let mut children = elements(node).rev();
        for child in children
            .by_ref()
            .take_while(|&n| n != element)
            .filter(|&n| is_drawable(n))
        {
            pending.push((Draw::Owner(child), inner.clone()));
        }
        pending.push((Draw::Shape(node, element, geometry), inner.clone()));
        pending.extend(
            children
                .filter(|&n| is_drawable(n))
                .map(|child| (Draw::Owner(child), inner.clone())),
        );
        return Ok(());
    }
    if let Some(source) = sample {
        if let Some(href) = node.unqualified_attribute("href") {
            let source = &source;
            let reader = ctx.reader.expect("picture-sampling decoder");
            if let Some(file) = ctx.file.references.get(href) {
                draw_reference(canvas, file, node, &inner.context(ctx), source, reader)?;
            } else {
                let picture = ctx
                    .file
                    .media
                    .get(href)
                    .with_context(|| ctx.error(node, "missing prepared sequence source"))?;
                if let Some(pixels) = picture.sample(&mut reader.borrow_mut(), source)? {
                    skia::footage(canvas, ctx.skia, &pixels)?;
                }
            }
            return Ok(());
        }
        inner.time = Some(Rc::new(source));
    }
    if ctx.rig.is_some() {
        return rig::schedule(ctx, node, &inner, pending);
    }
    pending.extend(
        elements(node)
            .rev()
            .filter(|&n| is_drawable(n))
            .map(|child| (Draw::Owner(child), inner.clone())),
    );
    Ok(())
}

fn draw_shape(
    canvas: &Canvas,
    ctx: &Moment<'_>,
    shape: Element<'_, '_>,
    node: Element<'_, '_>,
    geometry: &geometry::Geometry<'_, '_>,
) -> Result<()> {
    for shadow in filter::box_shadows(ctx, shape, node, geometry, false)? {
        skia::box_shadow(canvas, ctx.skia, &shadow)?;
    }
    for (region, stack) in &geometry.fills {
        fill(canvas, ctx, *stack, region, geometry.paint_bounds)?;
    }
    if let Some(stack) = child(shape, "fill").filter(|_| !node.has_tag_name("text")) {
        fill(canvas, ctx, stack, &geometry.region, geometry.paint_bounds)?;
    }
    for shadow in filter::box_shadows(ctx, shape, node, geometry, true)? {
        skia::box_shadow(canvas, ctx.skia, &shadow)?;
    }
    for stroke in elements(shape).filter(|n| n.has_tag_name("stroke")) {
        draw_stroke(canvas, ctx, stroke, geometry)?;
    }
    Ok(())
}

fn fill(
    canvas: &Canvas,
    ctx: &Moment<'_>,
    stack: Element<'_, '_>,
    region: &Region,
    bounds: Rect,
) -> Result<()> {
    if region.path.is_empty() {
        return Ok(());
    }
    let ctx = &Moment {
        to_pixels: &canvas.local_to_device(),
        ..*ctx
    };
    let inks = paint::inks(ctx, stack, bounds)?;
    if ctx.layers.discarded {
        return Ok(());
    }
    skia::fill(canvas, ctx.skia, &region.outline(), &inks)
}

fn draw_stroke(
    canvas: &Canvas,
    ctx: &Moment<'_>,
    stroke: Element<'_, '_>,
    geometry: &geometry::Geometry<'_, '_>,
) -> Result<()> {
    // Even a single magnified axis can expose facets. Keep the fit
    // isotropic so a shear or a stretch never changes arc-length ratios.
    let matrix = canvas.local_to_device_as_3x3();
    let scale = matrix.max_scale();
    let pixel = if scale.is_finite() && scale > 0. {
        1. / scale
    } else {
        1.
    };
    let mark = geometry::stroke_mark(ctx, stroke, geometry, Some(pixel))
        .with_context(|| ncf::location(ctx.file.doc.path(), stroke))?;
    let mark = match mark {
        geometry::Mark::Region(region) => {
            return fill(canvas, ctx, stroke, &region, geometry.paint_bounds);
        }
        geometry::Mark::Tone(mark) => mark,
    };
    if mark.footprint.path.is_empty() {
        return Ok(());
    }
    let ctx = &Moment {
        to_pixels: &canvas.local_to_device(),
        ..*ctx
    };
    let inks = paint::inks(ctx, stroke, geometry.paint_bounds)?;
    if let Some(visible) = canvas.device_clip_bounds() {
        let brush = child(stroke, "brush").unwrap_or(stroke);
        mark.check_copies(&matrix, visible)
            .map_err(|error| ctx.error(brush, error))?;
    }
    if ctx.layers.discarded {
        return Ok(());
    }
    let filtered = ctx.layers.filtered;
    skia::mark(canvas, ctx.skia, ctx.brushes, filtered, &mark.mark, &inks)
}

#[cfg(feature = "host-audio")]
pub(super) fn draw_mask(canvas: &Canvas, ctx: &Moment<'_>, mask: Element<'_, '_>) -> Result<()> {
    let state = canvas.save_count();
    let result = begin_mask_layer(canvas, ctx, mask, BlendMode::DstIn, None)
        .and_then(|source| source.map_or(Ok(()), |source| draw_owner(canvas, ctx, source)));
    canvas.restore_to_count(state);
    result
}

/// Open a coverage layer and return any painted source still to draw into it.
/// The caller restores the layer after the source has finished.
pub(super) fn begin_mask_layer<'a, 'input>(
    canvas: &Canvas,
    ctx: &Moment<'_>,
    mask: Element<'a, 'input>,
    blend: BlendMode,
    geometry: Option<&Path>,
) -> Result<Option<Element<'a, 'input>>> {
    let source = child(mask, "shape")
        .or_else(|| child(mask, "mesh"))
        .with_context(|| ctx.error(mask, "mask needs one source"))?;
    let kind = ctx.string(mask, "type", "")?;
    let mut brush = Paint::default();
    brush.set_blend_mode(blend);
    if kind == "luminance" {
        brush.set_color_filter(luma_color_filter::new());
    }
    canvas.save_layer(&SaveLayerRec::default().paint(&brush));
    match kind.as_str() {
        "geometry" if source.has_tag_name("mesh") => {
            rig::paint_mesh(canvas, ctx, source, true)?;
            Ok(None)
        }
        "geometry" => {
            let sampled;
            let path = match geometry {
                Some(path) => path,
                None => {
                    sampled = geometry_path(ctx, source)?;
                    &sampled
                }
            };
            let mut coverage = Paint::default();
            coverage
                .set_color(skia_safe::Color::WHITE)
                .set_anti_alias(true);
            canvas.draw_path(path, &coverage);
            Ok(None)
        }
        "luminance" | "alpha" => Ok(Some(source)),
        _ => bail!("{}", ctx.error(mask, "unknown mask type")),
    }
}

pub(super) fn geometry_path(ctx: &Moment<'_>, shape: Element<'_, '_>) -> Result<Path> {
    let Some(matrix) = transform(ctx, shape)? else {
        return Ok(Path::new());
    };
    let geometry = geometry::resolve(ctx, geometry::element(shape)?, false)?;
    ensure!(
        !geometry.is_open,
        "{}",
        ctx.error(shape, "a geometry mask requires a closed region")
    );
    geometry
        .region
        .path
        .try_make_transform(&matrix)
        .with_context(|| ctx.error(shape, "transformed geometry exceeds native coordinates"))
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
    use nothing_format::ncf::NcfDocument;
    use std::path::Path;
    use std::sync::Arc;

    #[test]
    fn deeply_grouped_scene_preserves_transforms_and_sibling_state() -> Result<()> {
        const DEPTH: usize = 8192;
        let scene = source(&format!(
            r##"<scene width="12" height="8">
                <group translate-x="4" opacity="0.5">{}<shape translate-x="2" translate-y="2">
                    <rect width="2" height="2"/>
                    <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                </shape>{}</group>
                <shape translate-x="2" translate-y="2">
                    <rect width="2" height="2"/>
                    <fill><paint><solid color="#FF0000FF"/></paint></fill>
                </shape>
            </scene>"##,
            "<group>".repeat(DEPTH),
            "</group>".repeat(DEPTH),
        ))?;
        let raster = scene.paint_frame(
            [12, 8],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::new(VideoReader::default()),
            None,
        )?;
        assert_eq!(pixel(&raster, 2, 2), [255, 0, 0, 255]);
        assert!((127..=128).contains(&pixel(&raster, 6, 2)[3]));
        #[cfg(feature = "host-audio")]
        {
            let time = ncf::frame_time(0, 24, 1);
            let hits = scene.pick(
                [12, 8],
                &time,
                true,
                crate::render::ncf::PickArea::Point(skia_safe::Point::new(6., 2.)),
                false,
            )?;
            assert_eq!(hits, vec![vec![0; DEPTH + 2]]);
            assert!(
                scene
                    .editor_pose([12, 8], &time, &hits[0], true, None)?
                    .is_some()
            );
        }
        Ok(())
    }

    #[test]
    fn painted_masks_can_own_deeply_nested_masks() -> Result<()> {
        const DEPTH: usize = 512;
        for (blend, filter) in [
            ("normal", ""),
            ("pass-through", ""),
            (
                "normal",
                r#"<backdrop-filter><blur sigma="1"/></backdrop-filter>"#,
            ),
        ] {
            let shape = format!(
                r##"<shape blend-mode="{blend}"><rect width="8" height="8"/>
                <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                {filter}<mask type="alpha">"##
            );
            let scene = source(&format!(
                r##"<scene width="4" height="4">{}<shape>
                <rect width="4" height="4"/>
                <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
            </shape>{}</scene>"##,
                shape.repeat(DEPTH),
                "</mask></shape>".repeat(DEPTH),
            ))?;
            let raster = scene.paint_frame(
                [4, 4],
                SampleTime::at(0, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::new(VideoReader::default()),
                None,
            )?;
            assert_eq!(pixel(&raster, 1, 1), [255; 4]);
            assert_eq!(pixel(&raster, 3, 3), [0; 4]);
        }
        Ok(())
    }

    #[test]
    fn single_fill_uses_the_completed_text_outline() -> Result<()> {
        let arithmetic = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/attached-drawables/arithmetic.ttf");
        let serif = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/fonts/PT_Serif/PTSerif-Regular.ttf");
        let scene = fixture(
            "conformance/fonts/caption.nothing",
            &[
                ("NCF Arithmetic", 400, &arithmetic),
                ("PT Serif", 400, &serif),
            ],
        )?;
        scene.visit_base_text(&scene.file, |ctx, node| {
            let geometry = crate::render::ncf::text::geometry(ctx, node, true)?;
            assert!(!geometry.region.path.is_empty());
            assert_eq!(geometry.fills.len(), 1);
            assert_eq!(
                geometry.fills[0].0.path.generation_id(),
                geometry.region.path.generation_id()
            );
            Ok(())
        })
    }

    #[test]
    fn a_referenced_cameras_view_composes_inside_the_placement() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let child = folder.path().join("child.nothing");
        std::fs::write(
            &child,
            r##"<scene width="8" height="8" camera="close" background="#00FF00FF">
          <camera id="close" center-x="2" center-y="2" zoom="2"/>
          <shape><rect anchor-u="0" anchor-v="0" offset-x="2" offset-y="2" width="1" height="1"/>
            <fill><paint><solid color="#FF0000FF"/></paint></fill>
          </shape></scene>"##,
        )?;
        let master = Arc::new(NcfDocument::parse(folder.path().join("master.nothing"), r##"<scene width="20" height="12" frame-rate="24" background="#0000FFFF">
          <sequence href="child.nothing" begin="0f" dur="1f" source-start="0s" translate-x="6" translate-y="2"/>
        </scene>"##.to_owned())?);
        let scene = Scene::prepare(
            master,
            Arc::default(),
            &mut |path| NcfDocument::open(path).map(Arc::new),
            &mut |_| {},
        )?;
        let picture = scene.paint_frame(
            [20, 12],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        assert_eq!(pixel(&picture, 5, 2), [0, 0, 255, 255]);
        assert_eq!(pixel(&picture, 6, 2), [0, 255, 0, 255]);
        assert_eq!(pixel(&picture, 10, 6), [255, 0, 0, 255]);
        assert_eq!(pixel(&picture, 14, 2), [0, 0, 255, 255]);
        Ok(())
    }

    #[test]
    fn pass_through_opacity_covers_overlapping_strokes_once() -> Result<()> {
        let scene = source(
            r##"<scene width="72" height="48" background="#000000FF">
              <group translate-x="0.25" translate-y="0.25" opacity="0.5">
                <shape>
                  <path d="M8 16H32"/>
                  <stroke stroke-width="4" stroke-linecap="round">
                    <paint><solid color="#FFFFFFFF"/></paint>
                  </stroke>
                </shape>
                <shape>
                  <path d="M20 8V24"/>
                  <stroke stroke-width="4" stroke-linecap="round">
                    <paint><solid color="#FFFFFFFF"/></paint>
                  </stroke>
                </shape>
              </group>
            </scene>"##,
        )?;
        let raster = scene.paint_frame(
            [72, 48],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        for (x, y) in [(12, 16), (20, 16), (20, 10)] {
            let [r, g, b, a] = pixel(&raster, x, y);
            assert!(r.abs_diff(128) <= 1 && r == g && g == b && a == 255);
        }
        let [r, g, b, a] = pixel(&raster, 6, 16);
        assert!((1..127).contains(&r) && r == g && g == b && a == 255);
        assert_eq!(pixel(&raster, 5, 16), [0, 0, 0, 255]);
        assert_eq!(pixel(&raster, 56, 32), [0, 0, 0, 255]);
        Ok(())
    }

    #[test]
    fn compound_path_winding_controls_fill_mask_and_boolean() -> Result<()> {
        let scene = fixture("conformance/compound-path.nothing", &[])?;
        for frame in [1, 0, 1] {
            let raster = scene.paint_frame(
                [72, 24],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::default(),
                None,
            )?;
            for x in [0, 24, 48] {
                assert_eq!(pixel(&raster, x + 4, 12), [255; 4]);
                assert_eq!(
                    pixel(&raster, x + 12, 12),
                    if frame == 0 { [255; 4] } else { [0; 4] }
                );
            }
        }
        Ok(())
    }

    #[test]
    fn blend_uses_the_assembled_paint_stack_within_its_drawable() -> Result<()> {
        let scene = source(
            r##"<scene width="64" height="48" background="#0000FFFF">
          <shape>
            <shape u="0" v="0" translate-x="-4">
              <rect anchor-u="0" anchor-v="0" width="14" height="12"/>
              <fill><paint><solid color="#00FF00FF"/></paint></fill>
            </shape>
            <rect anchor-u="0" anchor-v="0" offset-x="10" offset-y="10" width="20" height="12"/>
            <fill>
              <paint blend-mode="multiply"><solid color="#FF0000FF"/></paint>
              <paint><solid color="#FFFFFFFF"/></paint>
            </fill>
          </shape>
        </scene>"##,
        )?;
        let raster = scene.paint_frame(
            [64, 48],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        assert_eq!(pixel(&raster, 12, 15), [0, 255, 0, 255]);
        assert_eq!(pixel(&raster, 22, 15), [255; 4]);
        assert_eq!(pixel(&raster, 36, 15), [0, 0, 255, 255]);
        Ok(())
    }

    #[test]
    fn luminance_mask_multiplies_encoded_luminance_by_source_alpha() -> Result<()> {
        let scene = source(
            r##"<scene width="16" height="16"><shape>
          <rect anchor-u="0" anchor-v="0" width="16" height="16"/>
          <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
          <mask type="luminance"><shape>
            <rect anchor-u="0" anchor-v="0" offset-x="4" offset-y="4" width="8" height="8"/>
            <fill><paint><solid color="#00FF0080"/></paint></fill>
          </shape></mask>
        </shape></scene>"##,
        )?;
        let raster = scene.paint_frame(
            [16, 16],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        let [r, g, b, a] = pixel(&raster, 8, 8);
        assert!(a.abs_diff(92) <= 1, "{a}");
        assert_eq!([r, g, b], [a; 3]);
        assert_eq!(pixel(&raster, 1, 8), [0; 4]);
        Ok(())
    }
}
