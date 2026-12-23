//! Groups that change what is already painted below them.
use super::{
    Kept, bent,
    outline::{matrix, traced_at},
};
use anyhow::{Context, Result};
use nothing_picture::{Behind, Clip, Group, Item, Iter, Kind, Mask, Outline, Reading, Rule, Shape};
use skia_safe::{
    AlphaType, BlendMode, Canvas, ClipOp, Color, Color4f, ColorSpace, ColorType, FilterMode, IRect,
    ImageInfo, Matrix, Paint, Rect, RoundOut, Shader, Surface, TileMode,
    canvas::{SaveLayerFlags, SaveLayerRec},
    color_filters, image_filters, luma_color_filter, shaders,
};

/// A Gaussian reads next to nothing past this many deviations.
const SUPPORT_SIGMAS: f32 = 4.;
/// Pixels around a box that an antialiased edge can touch.
const ANTIALIAS_MARGIN: f32 = 4.;

/// Paint against what is below from here on, and in the end replace it by the
/// result as far as the group's mask, clip and opacity say. A mask that had to
/// be painted comes with its coverage.
pub(super) fn begin(
    canvas: &Canvas,
    kept: &Kept,
    group: &Group,
    inside: Iter<'_>,
    painted: Option<Coverage>,
) -> Result<()> {
    // The blur can read past the clip's edge. Gate only the replacement that
    // holds the softened picture and what stands in the group.
    if let Some(mut coverage) = coverage(canvas, kept, group, &inside, painted)? {
        // What stands in the group blends with the picture below. So cut the
        // clip out of the mask first, and gate the replacement once.
        coverage.finish(kept, group.clip.as_ref())?;
        canvas.clip_shader(with_opacity(coverage.shader()?, group.opacity)?, None);
        save_replacement(canvas);
    } else if group.opacity < 1. {
        let inside = group.behind.is_none().then_some(inside);
        fade(canvas, kept, inside, group.opacity)?;
    }
    match &group.behind {
        Some(behind) => soften(canvas, kept, behind, group.mask.as_ref()),
        None => Ok(()),
    }
}

/// Replace what is below by what is painted from here on, as far as an opacity
/// says. Only the box around `inside` changes, where that is known.
pub(super) fn fade(
    canvas: &Canvas,
    kept: &Kept,
    inside: Option<Iter<'_>>,
    opacity: f32,
) -> Result<()> {
    // A layer that starts from the picture below can ignore a hint about its
    // bounds, so clip it.
    if let Some(bounds) = inside.and_then(|inside| painted_bounds(kept, inside)) {
        clip_device_bounds(canvas, bounds);
    }
    let everywhere = shaders::color(Color::WHITE);
    canvas.clip_shader(with_opacity(everywhere, opacity)?, None);
    save_replacement(canvas);
    Ok(())
}

/// Where the mask of a group shows it, or everywhere if it only has a clip.
fn coverage(
    canvas: &Canvas,
    kept: &Kept,
    group: &Group,
    inside: &Iter<'_>,
    painted: Option<Coverage>,
) -> Result<Option<Coverage>> {
    Ok(match (&group.mask, painted) {
        (Some(_), Some(painted)) => Some(painted),
        (Some(mask), None) => {
            let bounds = mask_bounds(canvas, kept, group, mask, inside);
            let mut coverage = Coverage::new(canvas, bounds)?;
            begin_mask(coverage.canvas(), kept, mask, BlendMode::Src);
            Some(coverage)
        }
        (None, _) if group.clip.is_some() => {
            let mut everywhere = Coverage::new(canvas, None)?;
            everywhere.canvas().clear(Color::WHITE);
            Some(everywhere)
        }
        (None, _) => None,
    })
}

/// Open the layer of a mask and paint what is known of it. What paints a
/// painted mask still has to go into the layer. The caller restores it.
pub(super) fn begin_mask(canvas: &Canvas, kept: &Kept, mask: &Mask, blend: BlendMode) {
    let mut brush = Paint::default();
    brush.set_blend_mode(blend);
    if let Mask::Painted {
        reading: Reading::Brightness,
        ..
    } = mask
    {
        brush.set_color_filter(luma_color_filter::new());
    }
    canvas.save_layer(&SaveLayerRec::default().paint(&brush));
    match mask {
        Mask::Outline { place, outline } => {
            let mut white = Paint::default();
            white.set_color(Color::WHITE).set_anti_alias(true);
            canvas.draw_path(&traced_at(&kept.paths, place, outline), &white);
        }
        Mask::Silhouette(mesh) => bent::cover(canvas, mesh),
        Mask::Painted { .. } => {}
    }
}

/// Letters are merged into one even-odd outline. A layer with a corner of its
/// own would round their edges differently, so theirs stays as large as what
/// can be seen. A letter that stands alone looks like any other shape here.
fn holds_letters(shape: &Shape) -> bool {
    matches!(shape, Shape::Outline(outline)
        if matches!(&**outline, Outline::Trace(trace) if trace.rule() == Rule::EvenOdd))
}

pub(super) fn has_effects(group: &Group) -> bool {
    matches!(&group.merged, Some(merged) if !merged.effects.is_empty())
}

/// An outline shows nothing outside its box, so its coverage can stop there.
/// But something in the group can read or paint past that edge.
fn mask_bounds(
    canvas: &Canvas,
    kept: &Kept,
    group: &Group,
    mask: &Mask,
    inside: &Iter<'_>,
) -> Option<IRect> {
    let Mask::Outline { place, outline } = mask else {
        return None;
    };
    let reaches_out = |item: &Item| match &item.kind {
        Kind::BoxShadow(_) | Kind::Scene(_) => true,
        Kind::Group(group) => group.behind.is_some() || has_effects(group),
        Kind::Drawing(drawing) => holds_letters(&drawing.shape),
        Kind::Footage(_) | Kind::Bent(_) => false,
    };
    if group.behind.is_some() || !canvas.is_clip_rect() || inside.deep().any(reaches_out) {
        return None;
    }
    let path = traced_at(&kept.paths, place, outline);
    let mut bounds = canvas
        .local_to_device_as_3x3()
        .map_rect(path.bounds())
        .0
        .with_outset((ANTIALIAS_MARGIN, ANTIALIAS_MARGIN));
    let visible = Rect::from_irect(canvas.device_clip_bounds()?);
    (!path.is_empty() && bounds.is_finite() && bounds.intersect(visible))
        .then(|| bounds.round_out())
}

/// The box around everything in a group, in its units. Nothing if that isn't
/// certain, because something reaches past its own outline.
fn painted_bounds(kept: &Kept, items: Iter<'_>) -> Option<Rect> {
    // Groups nest thousands deep, so the outer ones wait on the heap. Each
    // box includes what stands in a group before it is mapped into the parent.
    let mut outer = Vec::new();
    let mut items = items;
    let mut bounds = Rect::default();
    loop {
        let Some(thing) = items.next() else {
            let Some((siblings, place, mut parent)) = outer.pop() else {
                return (!bounds.is_empty()).then_some(bounds);
            };
            if !bounds.is_empty() {
                Rect::join(&mut parent, Matrix::map_rect(&place, bounds).0);
            }
            (items, bounds) = (siblings, parent);
            continue;
        };
        let place = matrix(&thing.item.place);
        match &thing.item.kind {
            Kind::Drawing(drawing) if !holds_letters(&drawing.shape) => {
                let outline = match &drawing.shape {
                    Shape::Outline(outline) => outline,
                    Shape::Mark(mark) => &mark.footprint,
                };
                let covered = kept.paths.path(outline).compute_tight_bounds();
                bounds.join(place.map_rect(covered).0);
            }
            Kind::Group(
                group @ Group {
                    behind: None,
                    mask: None,
                    clip: None,
                    ..
                },
            ) if !has_effects(group) => {
                outer.push((items, place, bounds));
                (items, bounds) = (thing.inside, Rect::default());
            }
            _ => return None,
        }
    }
}

fn save_replacement(canvas: &Canvas) {
    // The clip gates the restore exactly once. Keep the content layer extent
    // so Graphite still samples fractional image transforms on the same grid.
    let mut replace = Paint::default();
    replace.set_blend_mode(BlendMode::Src);
    canvas.save_layer(
        &SaveLayerRec::default()
            .paint(&replace)
            .flags(SaveLayerFlags::INIT_WITH_PREVIOUS),
    );
}

/// Blur what is painted so far.
fn soften(canvas: &Canvas, kept: &Kept, behind: &Behind, mask: Option<&Mask>) -> Result<()> {
    let sigma = behind.sigma;
    let filter = image_filters::blur((sigma, sigma), None, None, None)
        .context("create Gaussian backdrop blur")?;
    let mut replace = Paint::default();
    replace.set_blend_mode(BlendMode::Src);
    let linear = ColorSpace::new_srgb_linear();
    let within = behind.within.as_ref().map(|edge| kept.paths.path(edge));
    let region = match (&within, mask) {
        (Some(within), _) => Some(within.clone()),
        // Without an edge of its own, only what the mask shows matters.
        (None, Some(Mask::Outline { place, outline })) => {
            Some(traced_at(&kept.paths, place, outline))
        }
        (None, _) => None,
    };
    let state = canvas.save();
    if let Some(path) = region {
        let support = SUPPORT_SIGMAS * sigma;
        clip_device_bounds(canvas, path.bounds().with_outset((support, support)));
    }
    // Work in linear light both for the Gaussian and for coverage at the
    // geometry edge. Return to the normal compositing space before drawing S.
    canvas.save_layer(
        &SaveLayerRec::default()
            .paint(&replace)
            .flags(SaveLayerFlags::F16_COLOR_TYPE | SaveLayerFlags::INIT_WITH_PREVIOUS)
            .color_space(&linear),
    );
    canvas.save();
    if let Some(path) = &within {
        canvas.clip_path(path, ClipOp::Intersect, true);
    }
    // Skia requests the Gaussian's input neighborhood from the previous device.
    // Only the restore is clipped by the panel geometry.
    canvas.save_layer(
        &SaveLayerRec::default()
            .paint(&replace)
            .flags(SaveLayerFlags::F16_COLOR_TYPE)
            .color_space(&linear)
            .backdrop(&filter)
            .backdrop_tile_mode(TileMode::Clamp),
    );
    canvas.restore_to_count(state);
    Ok(())
}

fn clip_device_bounds(canvas: &Canvas, bounds: Rect) {
    // Keep an antialiasing margin in device pixels, independent of the current transform.
    let bounds = canvas
        .local_to_device()
        .to_m33()
        .map_rect(bounds)
        .0
        .with_outset((ANTIALIAS_MARGIN, ANTIALIAS_MARGIN));
    if bounds.is_finite() {
        clip_device_rect(canvas, bounds.round_out());
    }
}

fn clip_device_rect(canvas: &Canvas, clip: Rect) {
    let local = canvas.local_to_device();
    canvas.reset_matrix();
    canvas.clip_rect(clip, ClipOp::Intersect, false);
    canvas.set_matrix(&local);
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

/// How much of a changed picture shows at each pixel.
pub(super) struct Coverage {
    surface: Surface,
    to_local: Matrix,
    state: usize,
}

impl Coverage {
    /// Nothing shows at first. Without `bounds` it is as large as what can be
    /// seen.
    pub(super) fn new(canvas: &Canvas, bounds: Option<IRect>) -> Result<Self> {
        let bounds = bounds
            .or_else(|| canvas.device_clip_bounds())
            .context("backdrop mask has no viewport")?;
        let local = canvas.local_to_device_as_3x3();
        let to_local = local
            .invert()
            .context("backdrop mask transform is singular")?;
        let origin = (bounds.left as f32, bounds.top as f32);
        let to_local = Matrix::concat(&to_local, &Matrix::translate(origin));
        let info = ImageInfo::new(
            (bounds.width(), bounds.height()),
            ColorType::RGBA8888,
            AlphaType::Premul,
            ColorSpace::new_srgb(),
        );
        let mut surface = canvas
            .new_surface(&info, None)
            .context("allocate backdrop mask")?;
        let mask = surface.canvas();
        mask.clear(Color::TRANSPARENT);
        mask.translate((-origin.0, -origin.1));
        mask.concat(&local);
        let state = mask.save_count();
        Ok(Self {
            surface,
            to_local,
            state,
        })
    }

    pub(super) fn canvas(&mut self) -> &Canvas {
        self.surface.canvas()
    }

    fn finish(&mut self, kept: &Kept, clip: Option<&Clip>) -> Result<()> {
        self.surface.canvas().restore_to_count(self.state);
        match clip {
            Some(clip) => bent::clip(self.surface.canvas(), kept, clip),
            None => Ok(()),
        }
    }

    fn shader(&mut self) -> Result<Shader> {
        self.surface
            .image_snapshot()
            .to_shader(
                Some((TileMode::Decal, TileMode::Decal)),
                FilterMode::Nearest,
                &self.to_local,
            )
            .context("sample backdrop mask coverage")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::{
        ncf::Scene,
        path::rasterize_in,
        skia::scene::{Tools, things},
    };
    use crate::{graphics::SampleTime, project::FrameRate};
    use nothing_format::ncf::NcfDocument;
    use nothing_picture::{Content, Items, Picture, Place};
    use std::sync::Arc;

    fn described(xml: &str) -> Result<Picture> {
        Scene::prepare(
            Arc::new(NcfDocument::parse("behind.nothing", xml.to_owned())?),
            Arc::default(),
            &mut |_| unreachable!(),
            &mut |_| {},
        )?
        .describe(
            [96, 72].into(),
            true,
            (SampleTime::at(0, None, 0), FrameRate(24, 1)),
            &Default::default(),
            None,
        )
    }

    /// Paint the first group of a scene over a stripe, turned and moved. Its
    /// layers are as large as they can be unless `bounded`. Returns the clip
    /// of its layer, too, and where the coverage of its mask lies.
    fn paint(
        picture: &Picture,
        clip: Rect,
        stripe: Rect,
        bounded: bool,
    ) -> Result<(Vec<u8>, IRect, Option<IRect>)> {
        let Content::Flat { items, .. } = &picture.scene.content else {
            unreachable!("the scene is flat");
        };
        let thing = items.iter().next().context("the scene is empty")?;
        let Kind::Group(group) = &thing.item.kind else {
            unreachable!("the scene starts with a group");
        };
        // A group that reads what is below can reach past its own shapes.
        let mut reader = Items::default();
        let at = reader.open();
        let behind = Some(Behind {
            sigma: 1.,
            within: None,
        });
        let reads = Group {
            behind,
            ..Group::default()
        };
        reader.close(at, Place::HERE, reads);
        let inside = if bounded {
            thing.inside.clone()
        } else {
            reader.iter()
        };
        let kept = Kept::default();
        let mut seen = (IRect::default(), None);
        let raster = rasterize_in([96, 72], [0; 2], Some(ColorSpace::new_srgb()), |canvas| {
            canvas.clear(Color::from_argb(255, 49, 70, 96));
            let mut paint = Paint::default();
            paint.set_color(Color::from_argb(255, 124, 155, 180));
            canvas.draw_rect(stripe, &paint);
            let state = canvas.save();
            canvas.clip_rect(clip, ClipOp::Intersect, false);
            canvas.translate((31.25, 22.75));
            canvas.rotate(18., None);
            seen.1 = coverage(canvas, &kept, group, &inside, None)?.map(|coverage| {
                let origin = canvas
                    .local_to_device_as_3x3()
                    .map_point(coverage.to_local.map_origin());
                let info = coverage.surface.image_info();
                IRect::from_pt_size(
                    (origin.x.round() as i32, origin.y.round() as i32),
                    info.dimensions(),
                )
            });
            begin(canvas, &kept, group, inside, None)?;
            seen.0 = canvas.device_clip_bounds().context("group clip is empty")?;
            let tools = Tools {
                kept: &kept,
                brushes: None,
                filtered: false,
            };
            things(canvas, tools, thing.inside.clone())?;
            canvas.restore_to_count(state);
            Ok(())
        })?;
        Ok((raster.rgba, seen.0, seen.1))
    }

    #[test]
    fn pass_through_group_clips_its_layer_without_changing_pixels() -> Result<()> {
        let picture = described(
            r##"<scene width="96" height="72">
                <group opacity="0.5">
                    <shape blend-mode="multiply">
                        <path d="M0 7Q5 -2 13 3" />
                        <stroke stroke-width="3" stroke-linecap="round">
                            <paint><solid color="#DD764DC0" /></paint>
                        </stroke>
                    </shape>
                </group>
            </scene>"##,
        )?;
        let paint = |bounded| {
            let everything = Rect::from_wh(96., 72.);
            let stripe = Rect::from_xywh(37., 0., 34., 72.);
            self::paint(&picture, everything, stripe, bounded)
        };
        let (rgba, clip, _) = paint(true)?;
        assert!(clip.width() < 32 && clip.height() < 32, "{clip:?}");
        let (reference, full, _) = paint(false)?;
        assert_eq!(full, IRect::from_wh(96, 72));
        assert_eq!(rgba, reference);
        Ok(())
    }

    #[test]
    fn geometry_mask_bounds_preserve_clipped_antialiasing_and_backdrop_reads() -> Result<()> {
        let paint = |bounded, with_backdrop| -> Result<_> {
            let effect = if with_backdrop {
                r#"<backdrop-filter><blur sigma="3"/></backdrop-filter>"#
            } else {
                ""
            };
            let picture = described(&format!(
                r##"<scene width="96" height="72">
                    <group opacity="0.6">
                        <mask type="geometry">
                            <shape><rect anchor-u="0" anchor-v="0" width="30.5" height="20.25"/></shape>
                        </mask>
                        <shape blend-mode="multiply">
                            <rect anchor-u="0" anchor-v="0" width="54" height="36"/>
                            {effect}
                            <fill><paint><solid color="#DD764DC0"/></paint></fill>
                        </shape>
                    </group>
                </scene>"##
            ))?;
            let clip = Rect::from_xywh(42., 0., 38., 72.);
            let stripe = Rect::from_xywh(48., 0., 23., 72.);
            let (rgba, clip, scratch) = self::paint(&picture, clip, stripe, bounded)?;
            Ok((rgba, clip, scratch.context("the group has no mask")?))
        };

        let (rgba, clip, scratch) = paint(true, false)?;
        let (reference, full_clip, full_scratch) = paint(false, false)?;
        let difference = rgba
            .chunks_exact(4)
            .zip(reference.chunks_exact(4))
            .position(|(actual, expected)| actual != expected);
        assert_eq!(difference, None, "first changed pixel in the clipped mask");
        assert_eq!(clip, full_clip, "preserve the content layer extent");
        assert_eq!(
            scratch.left, full_scratch.left,
            "the incoming clip cuts the mask"
        );
        assert!(
            scratch.width() < full_scratch.width() && scratch.height() < full_scratch.height(),
            "{scratch:?}"
        );

        let with_backdrop = paint(true, true)?;
        assert!(
            with_backdrop == paint(false, true)?,
            "backdrop-dependent output"
        );
        assert_eq!(
            with_backdrop.2, full_scratch,
            "backdrop reads need the original clip"
        );
        assert_ne!(
            with_backdrop.0, rgba,
            "the backdrop filter changes the output"
        );
        Ok(())
    }
}
