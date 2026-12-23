//! Walks through a picture and paints what stands in it.
use super::{
    BrushBatch, Kept, behind,
    behind::Coverage,
    bent, blend_mode, effect, ink, mark,
    outline::{color, matrix},
    pixels, space,
};
use crate::MAX_SURFACE_DIMENSION;
use anyhow::{Context, Result};
use nothing_picture::{
    Bent, Blend, Content, Drawing, Group, Iter, Kind, Mask, Picture, Place, Scene, Shape, Standing,
};
use skia_safe::{
    AlphaType, BlendMode, Canvas, ClipOp, Color, ColorSpace, ColorType, FilterMode, ImageInfo,
    Paint, Rect, canvas::SaveLayerRec,
};

/// What painting uses beside the picture.
#[derive(Clone, Copy)]
pub(super) struct Tools<'a> {
    pub(super) kept: &'a Kept,
    /// Paints marks on the device. Without it the processor does.
    pub(super) brushes: Option<&'a BrushBatch<'a>>,
    /// An effect applies to what is painted here. It can change the device
    /// grid and the precision of a layer.
    pub(super) filtered: bool,
}

/// The things at the start of a scene stay as they are for many frames. They
/// are painted once, with the background, and the others on top of that image.
#[derive(Clone, Copy, PartialEq)]
pub(in crate::render) enum Part {
    All,
    First(usize),
    After(usize),
}

pub(super) fn paint(
    canvas: &Canvas,
    tools: Tools<'_>,
    picture: &Picture,
    part: Part,
) -> Result<()> {
    canvas.scale((picture.scale[0], picture.scale[1]));
    scene(canvas, tools, &picture.scene, part)
}

pub(super) fn edges(scene: &Scene) -> Rect {
    let [width, height] = scene.extent;
    Rect::from_wh(width as f32, height as f32)
}

fn scene(canvas: &Canvas, tools: Tools<'_>, scene: &Scene, part: Part) -> Result<()> {
    let state = canvas.save();
    let edges = edges(scene);
    canvas.clip_rect(edges, ClipOp::Intersect, true);
    let painted = match &scene.content {
        Content::Flat { view, items } => {
            if let Some(background) = &scene.background
                && !matches!(part, Part::After(_))
            {
                let mut brush = Paint::default();
                brush.set_color4f(color(background), None);
                canvas.draw_rect(edges, &brush);
            }
            stand(canvas, view);
            let items = match part {
                Part::All => items.iter(),
                Part::First(count) => items.iter().split(count).0,
                Part::After(count) => items.iter().split(count).1,
            };
            things(canvas, tools, items)
        }
        Content::Space(space) => space::paint(canvas, tools, scene, space),
    };
    canvas.restore_to_count(state);
    painted
}

/// Use a thing's own units from here on.
fn stand(canvas: &Canvas, place: &Place) {
    if *place != Place::HERE {
        canvas.concat(&matrix(place));
    }
}

/// A group on its way: how the canvas stood before it, and whether an effect
/// around it applies.
struct Open<'a> {
    thing: Standing<'a>,
    group: &'a Group,
    /// Whether it changes what is below it, see [`changes_below`].
    below: bool,
    state: usize,
    filtered: bool,
}

enum Step<'a> {
    /// The rest of a list, and whether an effect applies to it.
    Things(Iter<'a>, bool),
    /// The mask of a group that changes what is below it is painted.
    Masked(Open<'a>),
    /// Everything in a group is painted, inside the layer of its effects.
    Inside(Open<'a>, Option<usize>),
    /// The mask of any other group is painted.
    Restore(usize),
}

/// Scenes nest thousands of groups, so the ones that are open wait on the
/// heap.
pub(super) fn things(destination: &Canvas, tools: Tools<'_>, items: Iter<'_>) -> Result<()> {
    let start = destination.save_count();
    let mut masks = Vec::<Coverage>::new();
    let mut pending = vec![Step::Things(items, tools.filtered)];
    while let Some(step) = pending.pop() {
        let painted = match step {
            Step::Masked(_) => masks.pop(),
            _ => None,
        };
        let canvas = masks.last_mut().map_or(destination, Coverage::canvas);
        let result = match step {
            Step::Things(mut items, filtered) => {
                let Some(thing) = items.next() else {
                    continue;
                };
                pending.push(Step::Things(items, filtered));
                let tools = Tools { filtered, ..tools };
                let state = canvas.save();
                stand(canvas, &thing.item.place);
                let (kept, images) = (tools.kept, &tools.kept.images);
                let painted = match &thing.item.kind {
                    Kind::Group(group) => {
                        let group = Open {
                            thing,
                            group,
                            below: changes_below(canvas, group),
                            state,
                            filtered,
                        };
                        match open(canvas, tools, group, &mut pending) {
                            Ok(mask) => {
                                masks.extend(mask);
                                continue;
                            }
                            Err(error) => Err(error),
                        }
                    }
                    Kind::Drawing(Drawing { shape, inks }) => match shape {
                        Shape::Outline(outline) => ink::fill_outline(canvas, kept, outline, inks),
                        Shape::Mark(mark) => mark::paint(canvas, tools, mark, inks),
                    },
                    Kind::BoxShadow(shadow) => effect::box_shadow(canvas, &kept.paths, shadow),
                    Kind::Footage(frame) => pixels::draw(canvas, images, frame),
                    Kind::Bent(bent) => bent::draw(canvas, images, bent, bent::Surface::Composite),
                    Kind::Scene(scene) => placed(canvas, tools, scene),
                };
                canvas.restore_to_count(state);
                painted
            }
            Step::Masked(group) => fill(canvas, tools, group, painted, &mut pending),
            Step::Inside(group, effects) => close(canvas, tools, group, effects, &mut pending),
            Step::Restore(state) => {
                canvas.restore_to_count(state);
                Ok(())
            }
        };
        if let Err(error) = result {
            destination.restore_to_count(start);
            return Err(error);
        }
    }
    Ok(())
}

/// Paint a placed scene. The layer that holds it can be larger or smaller than
/// the scene. But a blur of what is behind ends at the scene's own edges, and
/// Skia ends one only at the edges of a surface.
fn placed(canvas: &Canvas, tools: Tools<'_>, placed: &Scene) -> Result<()> {
    match placed.content {
        Content::Flat { .. } if placed.softens => alone(canvas, tools, placed),
        _ => scene(canvas, tools, placed, Part::All),
    }
}

/// How many pixels a unit takes on a canvas, across and down.
pub(super) fn units(canvas: &Canvas) -> [f32; 2] {
    let matrix = canvas.local_to_device_as_3x3();
    [(1., 0.), (0., 1.)].map(|axis| matrix.map_vector(axis).length())
}

/// The whole pixels that a scene gets when it is painted by itself, where a
/// unit takes so many.
pub(in crate::render) fn own_size(extent: [f64; 2], units: [f32; 2]) -> [u32; 2] {
    std::array::from_fn(|axis| {
        (extent[axis] * f64::from(units[axis]))
            .ceil()
            .clamp(1., f64::from(MAX_SURFACE_DIMENSION)) as u32
    })
}

/// Paint a scene on a surface of its own and lay that down.
fn alone(canvas: &Canvas, tools: Tools<'_>, placed: &Scene) -> Result<()> {
    let edges = edges(placed);
    let size = own_size(placed.extent, units(canvas));
    let [width, height] = size.map(|side| side as i32);
    let info = ImageInfo::new(
        (width, height),
        ColorType::RGBA8888,
        AlphaType::Premul,
        ColorSpace::new_srgb(),
    );
    let mut surface = canvas
        .new_surface(&info, None)
        .context("allocate referenced backdrop scope")?;
    let target = surface.canvas();
    target.clear(Color::TRANSPARENT);
    target.scale((
        size[0] as f32 / edges.width(),
        size[1] as f32 / edges.height(),
    ));
    scene(target, tools, placed, Part::All)?;
    let mut brush = Paint::default();
    brush.set_anti_alias(true);
    canvas.draw_image_rect_with_sampling_options(
        surface.image_snapshot(),
        None,
        edges,
        FilterMode::Linear,
        &brush,
    );
    Ok(())
}

/// Start a group. If its mask has to be painted before anything else, this
/// returns what it is painted on.
fn open<'a>(
    canvas: &Canvas,
    tools: Tools<'_>,
    open: Open<'a>,
    pending: &mut Vec<Step<'a>>,
) -> Result<Option<Coverage>> {
    // Nothing shows past the edges.
    if canvas.is_clip_empty() {
        canvas.restore_to_count(open.state);
        return Ok(None);
    }
    if open.group.opacity == 0. {
        // Nothing of it shows. But the layer that would hold it can end a pass
        // of the device, and edges that meet blend differently across two
        // passes.
        if open.below {
            behind::fade(canvas, tools.kept, Some(open.thing.inside), 0.)?;
        } else {
            let blend = open.group.merged.as_ref().map(|merged| merged.blend);
            merge(canvas, blend.unwrap_or(Blend::Normal), 0.);
        }
        canvas.restore_to_count(open.state);
        return Ok(None);
    }
    if open.below
        && let Some(mask @ Mask::Painted { .. }) = &open.group.mask
    {
        let mut coverage = Coverage::new(canvas, None)?;
        behind::begin_mask(coverage.canvas(), tools.kept, mask, BlendMode::Src);
        let (mask, filtered) = (open.thing.mask.clone(), open.filtered);
        pending.push(Step::Masked(open));
        pending.push(Step::Things(mask, filtered));
        return Ok(Some(coverage));
    }
    fill(canvas, tools, open, None, pending)?;
    Ok(None)
}

/// Whether the mask, the clip and the opacity have to choose between what was
/// below and what the group made of it. Otherwise it is the same to apply them
/// to the image of a merged group before that is laid down.
///
/// Skia finds the way back from the device to a mask's units only if the group
/// isn't tiny. A tiny one is always painted on an image of its own, because
/// what stands in it can be large again.
fn changes_below(canvas: &Canvas, group: &Group) -> bool {
    let masked = group.mask.is_some() || group.clip.is_some();
    (group.merged.is_none() || group.behind.is_some())
        && (!masked || canvas.local_to_device_as_3x3().invert().is_some())
}

/// Give a group an image of its own, to be laid on what is below.
fn merge(canvas: &Canvas, blend: Blend, opacity: f32) {
    if blend == Blend::Normal {
        canvas.save_layer_alpha_f(None, opacity);
    } else {
        canvas.save_layer(&SaveLayerRec::default().paint(&laid(blend, opacity)));
    }
}

fn laid(blend: Blend, opacity: f32) -> Paint {
    let mut composite = Paint::default();
    composite
        .set_blend_mode(blend_mode(blend))
        .set_alpha_f(opacity);
    composite
}

fn fill<'a>(
    canvas: &Canvas,
    tools: Tools<'_>,
    open: Open<'a>,
    painted: Option<Coverage>,
    pending: &mut Vec<Step<'a>>,
) -> Result<()> {
    let group = open.group;
    let blend = group.merged.as_ref().map(|merged| merged.blend);
    if open.below {
        behind::begin(
            canvas,
            tools.kept,
            group,
            open.thing.inside.clone(),
            painted,
        )?;
        if let Some(blend) = blend {
            merge(canvas, blend, 1.);
        }
    } else {
        let blend = blend.unwrap_or(Blend::Normal);
        if let Some(bent) = only_bent(&open.thing, group) {
            let paint = laid(blend, group.opacity);
            bent::draw_faded(canvas, tools.kept, bent, &paint, group.clip.as_ref())?;
            canvas.restore_to_count(open.state);
            return Ok(());
        }
        merge(canvas, blend, group.opacity);
    }
    let effects = match &group.merged {
        Some(merged) => effect::begin(canvas, &merged.effects)?,
        None => None,
    };
    let filtered = open.filtered || effects.is_some();
    let inside = open.thing.inside.clone();
    pending.push(Step::Inside(open, effects));
    pending.push(Step::Things(inside, filtered));
    Ok(())
}

fn close<'a>(
    canvas: &Canvas,
    tools: Tools<'_>,
    open: Open<'a>,
    effects: Option<usize>,
    pending: &mut Vec<Step<'a>>,
) -> Result<()> {
    let filtered = open.filtered || effects.is_some();
    if let Some(effects) = effects {
        canvas.restore_to_count(effects);
    }
    if !open.below {
        if let Some(clip) = &open.group.clip {
            bent::clip(canvas, tools.kept, clip)?;
        }
        if let Some(mask) = &open.group.mask {
            behind::begin_mask(canvas, tools.kept, mask, BlendMode::DstIn);
            if matches!(mask, Mask::Painted { .. }) {
                pending.push(Step::Restore(open.state));
                pending.push(Step::Things(open.thing.mask, filtered));
                return Ok(());
            }
        }
    }
    canvas.restore_to_count(open.state);
    Ok(())
}

/// The bent image of a group that holds nothing else.
fn only_bent<'a>(thing: &Standing<'a>, group: &Group) -> Option<&'a Bent> {
    let mut inside = thing.inside.clone();
    let first = inside.next()?;
    match &first.item.kind {
        Kind::Bent(bent)
            if !behind::has_effects(group)
                && group.mask.is_none()
                && first.item.place == Place::HERE
                && inside.next().is_none() =>
        {
            Some(bent)
        }
        _ => None,
    }
}

#[cfg(all(
    test,
    feature = "skia-gpu",
    target_os = "macos",
    target_arch = "aarch64"
))]
mod tests {
    use super::*;
    use crate::{RenderBackend, RenderPainter, render::gpu::Gpu};
    use nothing_picture::{Color, Fill, Ink, Items, Merged, Outline, Rule, Shared, Trace, Verb};

    #[test]
    fn a_hidden_group_ends_a_pass_of_the_device_like_an_empty_one() -> Result<()> {
        let mut gpu = Gpu::new_for_backend(RenderBackend::Metal, RenderPainter::Gpu)?;
        let verbs = vec![Verb::Move, Verb::Line, Verb::Line, Verb::Close];
        let corners = vec![[40., 30.], [110., 39.], [71., 90.]];
        let edge = Trace::new(verbs, corners, Vec::new(), Rule::NonZero).unwrap();
        let edge = Shared::new(Outline::Trace(edge));
        let triangle = |red, blue| {
            let color = Color {
                red,
                green: 0.,
                blue,
                alpha: 1.,
            };
            Kind::Drawing(Drawing {
                shape: Shape::Outline(edge.clone()),
                inks: vec![Ink {
                    fill: Fill::Color(color),
                    blend: Blend::Normal,
                }],
            })
        };
        // Two triangles on the same spot, and a group between them.
        let mut paint = |between: Option<Group>| -> Result<Vec<u8>> {
            let mut items = Items::default();
            items.push(Place::HERE, triangle(1., 0.));
            if let Some(group) = between {
                let at = items.open();
                items.close(at, Place::HERE, group);
            }
            items.push(Place::HERE, triangle(0., 1.));
            let picture = Picture::of([150, 120], items);
            let (texture, _) = gpu.skia_for_test().paint_picture(&picture, None)?;
            gpu.read_texture(&texture)
        };
        let multiplied = |opacity| Group {
            merged: Some(Merged::new(Blend::Multiply)),
            opacity,
            ..Group::default()
        };
        let straight = |opacity| Group {
            opacity,
            ..Group::default()
        };
        let two_passes = paint(Some(multiplied(1.)))?;
        assert_ne!(paint(None)?, two_passes);
        assert!(paint(Some(multiplied(0.)))? == two_passes);
        assert!(paint(Some(straight(0.)))? == two_passes);
        Ok(())
    }
}
