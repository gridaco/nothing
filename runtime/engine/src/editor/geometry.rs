//! Nominal-frame geometry in composition pixels, using the painter's evaluated spaces.
mod coverage;
mod outline;

use crate::{
    Project,
    graphics::{Content, Graphic, SampleTime, uses_footage},
    inspect::{Inspection, Placement},
    project_watch::InputOwner,
    render::{LayerSample, affine::LayerSpace, ncf::Sight, sample_layer},
};
use anyhow::{Context, Result, ensure};
use coverage::{
    Bounds, Clip, Coverage, Point, bounds_of, contains, corners, evaluate_leaf, has_area,
    intersect_polygon, point_coverage, sample_clip, uncertain_paint,
};
pub(super) use coverage::{GeometryAssets, NativeCoverageCache};
use nothing_editor_hud::TransformBox;
use nothing_format::ncf::UnqualifiedAttributes;
use nothing_picture::{Pen, Place, Rule};
pub use outline::{Mark, Outline};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// Address of an authored drawable within a single accepted document revision.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayerRef {
    pub occurrence: String,
    /// Zero-based indexes through authored sibling lists, including groups.
    pub layers: Vec<usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    Visible,
    Disabled,
    Inactive,
    Empty,
    Indeterminate,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerGeometry {
    pub target: LayerRef,
    pub visibility: Visibility,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_frame: Option<u32>,
    /// Left, top, right, bottom, in authored layer pixels before masking.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_bounds: Option<[f64; 4]>,
    /// Two affine rows mapping a homogeneous local point into the picture.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_to_composition: Option<[[f64; 3]; 2]>,
    /// Transformed bounds ordered clockwise from the local top left.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub composition_quad: Option<[[f64; 2]; 4]>,
    /// Local geometric clip bounds from ancestors through the layer itself.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub clips: Vec<GeometryClip>,
    /// What to draw to point the layer out: the part of its box that shows,
    /// and the marks of its kind.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outline: Option<Outline>,
}

impl LayerGeometry {
    pub(super) fn visible_outline(&self) -> Option<&Outline> {
        self.outline.as_ref().filter(|outline| {
            !outline.showing.is_empty()
                && matches!(
                    self.visibility,
                    Visibility::Visible | Visibility::Indeterminate
                )
        })
    }

    pub(super) fn visible_bounds(&self) -> Option<[f64; 4]> {
        bounds_of(self.visible_outline()?.showing.iter().copied())
    }
}

pub(super) fn picture_bounds(points: impl IntoIterator<Item = [f64; 2]>) -> Option<[f64; 4]> {
    bounds_of(points)
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeometryClip {
    pub local_to_composition: [[f64; 3]; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mask_bounds: Option<[f64; 4]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wipe_right: Option<f64>,
    pub empty: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct HitTest {
    /// Known layers in front-to-back paint order, stopping at unknown coverage.
    pub hits: Vec<LayerRef>,
    pub indeterminate: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub obstruction: Option<LayerRef>,
    /// The primary shot placement when a point reaches its implicit footage.
    #[serde(rename = "fallbackPlacement", skip_serializing_if = "Option::is_none")]
    pub fallback_placement: Option<String>,
}

fn layers_at<'a>(project: &'a Project, placement: &Placement) -> Option<&'a [Graphic]> {
    match placement.owner {
        Some(InputOwner::Shot(index)) => Some(&project.shots.get(index)?.graphics),
        Some(InputOwner::Overlay(index)) => Some(&project.overlays.get(index)?.graphics),
        None if placement.path == "V2:graphics@0" => Some(&project.graphics),
        _ => None,
    }
}

fn children(layer: &Graphic) -> &[Graphic] {
    match &layer.content {
        Content::Group { children } | Content::TransformGroup { children } => children,
        _ => &[],
    }
}

pub(super) fn layer_source<'a>(
    project: &'a Project,
    inspection: &Inspection,
    layer: &LayerRef,
) -> Option<&'a Graphic> {
    let placement = inspection.placement(&layer.occurrence)?;
    let mut siblings = layers_at(project, placement)?;
    let (last, parents) = layer.layers.split_last()?;
    for &index in parents {
        siblings = children(siblings.get(index)?);
    }
    siblings.get(*last)
}

fn ncf_scene<'a>(
    project: &'a Project,
    placement: &Placement,
) -> Option<(
    &'a std::sync::Arc<crate::render::ncf::Scene>,
    crate::FrameRate,
    bool,
)> {
    let [layer] = layers_at(project, placement)? else {
        return None;
    };
    match &layer.content {
        Content::Ncf {
            scene,
            fps,
            standalone,
        } => Some((scene, *fps, *standalone)),
        _ => None,
    }
}

pub fn layer_exists(project: &Project, inspection: &Inspection, layer: &LayerRef) -> bool {
    if let Some((scene, _, _)) = inspection
        .placement(&layer.occurrence)
        .and_then(|placement| ncf_scene(project, placement))
    {
        return !layer.layers.is_empty()
            && nothing_format::ncf::node_at(&scene.document().xml(), &layer.layers).is_ok_and(
                |node| {
                    matches!(
                        node.tag_name().name(),
                        "shape" | "group" | "sequence" | "plane"
                    ) || (node.has_tag_name("camera")
                        && node.unqualified_attribute("projection") == Some("perspective"))
                },
            );
    }
    layer_source(project, inspection, layer).is_some()
}

pub(super) struct NcfSample<'a> {
    pub scene: &'a std::sync::Arc<crate::render::ncf::Scene>,
    pub time: nothing_format::ncf::ExactTime,
    pub standalone: bool,
}

pub(super) fn ncf_sample<'a>(
    project: &'a Project,
    inspection: &Inspection,
    frame: u32,
    layer: &LayerRef,
) -> Option<NcfSample<'a>> {
    let placement = inspection.placement(&layer.occurrence)?;
    let [start, end] = placement.project;
    if !placement.enabled || !(start..end).contains(&frame) {
        return None;
    }
    let (scene, fps, standalone) = ncf_scene(project, placement)?;
    Some(NcfSample {
        scene,
        time: nothing_format::ncf::frame_time(frame - start + placement.inpoint, fps.0, fps.1),
        standalone,
    })
}

pub(super) fn ncf_pose(
    project: &Project,
    inspection: &Inspection,
    frame: u32,
    layer: &LayerRef,
    pose: Option<&crate::render::ncf::ArtworkPatch>,
) -> Result<Option<crate::render::ncf::EditorPose>> {
    let Some(sample) = ncf_sample(project, inspection, frame, layer) else {
        return Ok(None);
    };
    sample.scene.editor_pose(
        project.size,
        &sample.time,
        &layer.layers,
        sample.standalone,
        pose,
    )
}

pub(super) fn affine(place: &Place) -> super::transform::Affine {
    let [[a, b], [c, d], [e, f]] = place.columns();
    super::transform::Affine { a, b, c, d, e, f }
}

/// A box of a layer, with where that stands.
pub(super) fn transform_box(bounds: &nothing_picture::Bounds, sight: &Sight) -> TransformBox {
    TransformBox::new(sides(bounds), affine(&sight.place()).rows())
}

/// Left, top, right, bottom.
fn sides(bounds: &nothing_picture::Bounds) -> [f64; 4] {
    let ([left, top], [right, bottom]) = (bounds.min, bounds.max);
    [left, top, right, bottom]
}

/// An ordinal can be rebound to an unchanged branch when each selected child
/// is distinguishable from its siblings.
fn unique_branch<'a>(
    project: &'a Project,
    inspection: &Inspection,
    layer: &LayerRef,
) -> Option<&'a Graphic> {
    let mut siblings = layers_at(project, inspection.placement(&layer.occurrence)?)?;
    let root = siblings.get(*layer.layers.first()?)?;
    for &index in &layer.layers {
        let selected = siblings.get(index)?;
        if siblings
            .iter()
            .filter(|sibling| *sibling == selected)
            .take(2)
            .count()
            != 1
        {
            return None;
        }
        siblings = children(selected);
    }
    Some(root)
}

/// The kind and the name of each layer on the way down to `layer`, where
/// every one of them has a name no sibling shares.
fn named_branch<'a>(
    project: &'a Project,
    inspection: &Inspection,
    layer: &LayerRef,
) -> Option<Vec<(std::mem::Discriminant<Content>, &'a str)>> {
    let mut siblings = layers_at(project, inspection.placement(&layer.occurrence)?)?;
    let mut branch = Vec::new();
    for &index in &layer.layers {
        let selected = siblings.get(index)?;
        let name = selected.name.as_deref()?;
        if siblings
            .iter()
            .filter(|sibling| sibling.name.as_deref() == Some(name))
            .count()
            != 1
        {
            return None;
        }
        branch.push((std::mem::discriminant(&selected.content), name));
        siblings = children(selected);
    }
    Some(branch)
}

/// Whether a reference finds the same layer in two films by what it is
/// called: a layer of the same kind and name at the same place, under
/// parents that are. A layer whose own values an outside edit changed is
/// still that layer.
// TODO(editor): Find a layer by its id once the format writes one.
fn same_named_layer(
    before: (&Project, &Inspection),
    after: (&Project, &Inspection),
    layer: &LayerRef,
) -> bool {
    let old = named_branch(before.0, before.1, layer);
    old.is_some() && old == named_branch(after.0, after.1, layer)
}

pub(super) fn retains_layer(
    before: (&Project, &Inspection),
    after: (&Project, &Inspection),
    layer: &LayerRef,
) -> bool {
    let scene = |(project, inspection): (&Project, &Inspection)| {
        inspection
            .placement(&layer.occurrence)
            .and_then(|placement| ncf_scene(project, placement))
            .map(|(scene, _, _)| std::sync::Arc::clone(scene))
    };
    match (scene(before), scene(after)) {
        (Some(old), Some(new)) => old.retains_layer(&new, &layer.layers),
        (None, None) => {
            let old = unique_branch(before.0, before.1, layer);
            old.is_some() && old == unique_branch(after.0, after.1, layer)
                || same_named_layer(before, after, layer)
        }
        _ => false,
    }
}

fn root_space(project: &Project, owner: Option<InputOwner>, clock: u32) -> LayerSpace {
    let transform = match owner {
        Some(InputOwner::Shot(index)) => project.shots[index]
            .camera_at(clock)
            .and_then(|camera| camera.affine(SampleTime::at(clock, None, 0), project.size)),
        _ => None,
    };
    LayerSpace {
        origin: [0; 2],
        transform,
    }
}

fn content_in_scope(
    layer: &Graphic,
    local_frame: u32,
    scope_clock: u32,
) -> Option<Cow<'_, Content>> {
    let content = layer.content_at(local_frame, 0.)?;
    // Video's source interval uses the paint scope's clock, even under a layer span.
    if let Content::Video(clip) = content.as_ref() {
        clip.source_frame(scope_clock)?;
    }
    Some(content)
}

pub(super) fn resolve(
    project: &Project,
    inspection: &Inspection,
    assets: GeometryAssets<'_>,
    frame: u32,
    target: &LayerRef,
    pose: Option<&crate::render::ncf::ArtworkPatch>,
) -> Result<LayerGeometry> {
    ensure!(frame < inspection.duration, "frame outside project");
    ensure!(
        layer_exists(project, inspection, target),
        "unknown layer occurrence"
    );
    let placement = inspection.placement(&target.occurrence).unwrap();
    let mut view = LayerGeometry {
        target: target.clone(),
        visibility: Visibility::Inactive,
        local_frame: None,
        local_bounds: None,
        local_to_composition: None,
        composition_quad: None,
        clips: Vec::new(),
        outline: None,
    };
    if !placement.enabled {
        view.visibility = Visibility::Disabled;
        return Ok(view);
    }
    let [start, end] = placement.project;
    if !(start..end).contains(&frame) {
        return Ok(view);
    }
    let mut siblings = layers_at(project, placement).unwrap();
    // The painter reads a placement from its in-point on, and so must its outline.
    let scope_clock = frame - start + placement.inpoint;
    if ncf_scene(project, placement).is_some() {
        view.local_frame = Some(scope_clock);
        if let Some(pose) = ncf_pose(project, inspection, frame, target, pose)? {
            let quad = pose.bounds.corners().map(|corner| pose.sight.at(corner));
            let [Some(a), Some(b), Some(c), Some(d)] = quad else {
                return Ok(view);
            };
            let quad = [a, b, c, d];
            let window = [
                0.,
                0.,
                f64::from(project.size[0]),
                f64::from(project.size[1]),
            ];
            view.visibility = Visibility::Visible;
            view.local_bounds = Some(sides(&pose.bounds));
            let place = pose.sight.place();
            view.local_to_composition =
                (!pose.sight.is_in_space()).then_some([place.across, place.down]);
            view.composition_quad = Some(quad);
            view.outline = Some(Outline {
                showing: intersect_polygon(quad.to_vec(), LayerSpace::default(), window),
                marks: vec![],
                window: corners(window).to_vec(),
            });
        }
        return Ok(view);
    }
    let mut clock = scope_clock;
    let mut space = root_space(project, placement.owner, clock);
    let mut clips = Vec::new();
    let mut uncertain = false;
    let (last, parents) = target.layers.split_last().unwrap();
    for &index in parents {
        let layer = &siblings[index];
        let Some(sample) = sample_layer(layer, space, clock, 0.) else {
            return Ok(view);
        };
        if sample.opacity == 0. {
            view.visibility = Visibility::Empty;
            return Ok(view);
        }
        if matches!(layer.content, Content::Group { .. }) {
            let clip = sample_clip(
                layer,
                &sample,
                scope_clock,
                ([0; 2], project.size),
                assets.rasters,
            )?;
            if clip.constrained() {
                clips.push(clip);
            }
            uncertain |= uncertain_paint(layer);
        }
        siblings = children(layer);
        clock = sample.frame;
        space = sample.space;
    }
    let layer = &siblings[*last];
    let Some(sample) = sample_layer(layer, space, clock, 0.) else {
        return Ok(view);
    };
    let Some(content) = content_in_scope(layer, sample.frame, scope_clock) else {
        return Ok(view);
    };
    view.local_frame = Some(sample.frame);
    view.local_to_composition = Some(sample.space.rows());
    let leaf = evaluate_leaf(layer, &content, sample.frame, assets)?;
    let raster = if matches!(*content, Content::Group { .. }) {
        Some(([0; 2], project.size))
    } else {
        leaf.as_ref().map(|leaf| leaf.raster)
    };
    if let Some(raster) = raster {
        let clip = sample_clip(layer, &sample, scope_clock, raster, assets.rasters)?;
        if clip.constrained() {
            clips.push(clip);
        }
    }
    view.clips = clips.iter().map(Clip::geometry).collect();
    if sample.opacity == 0. {
        view.visibility = Visibility::Empty;
        return Ok(view);
    }
    uncertain |= uncertain_paint(layer);
    let local_bounds = match &leaf {
        Some(leaf) => leaf.bounds(),
        None if matches!(
            *content,
            Content::Group { .. } | Content::TransformGroup { .. }
        ) =>
        {
            let mut extents = None;
            if !collect_group_bounds(
                children(layer),
                &sample,
                sample.space,
                scope_clock,
                assets,
                &mut extents,
            )? {
                view.visibility = Visibility::Indeterminate;
                return Ok(view);
            }
            extents
        }
        None => {
            view.visibility = Visibility::Indeterminate;
            return Ok(view);
        }
    };
    let Some(local_bounds) = local_bounds else {
        view.visibility = Visibility::Empty;
        return Ok(view);
    };
    let quad = corners(local_bounds).map(|p| sample.space.to_composition(p));
    view.local_bounds = Some(local_bounds);
    view.composition_quad = Some(quad);
    view.outline = Some(outline::describe(
        &outline::Subject {
            content: &content,
            space: sample.space,
            leaf: leaf.as_ref(),
        },
        quad,
        &clips,
        project.size,
    ));
    let intersects = |region| {
        let polygon = corners(region)
            .map(|p| sample.space.to_composition(p))
            .to_vec();
        has_area(
            &clips
                .iter()
                .fold(polygon, |polygon, clip| clip.shape(polygon)),
        )
    };
    let intersects = leaf.as_ref().map_or_else(
        || intersects(local_bounds),
        |leaf| leaf.regions().any(intersects),
    );
    view.visibility = if uncertain {
        Visibility::Indeterminate
    } else if intersects {
        Visibility::Visible
    } else {
        Visibility::Empty
    };
    Ok(view)
}

fn collect_group_bounds(
    layers: &[Graphic],
    group: &LayerSample,
    target_space: LayerSpace,
    scope_clock: u32,
    assets: GeometryAssets<'_>,
    extents: &mut Option<Bounds>,
) -> Result<bool> {
    for layer in layers {
        let Some(sample) = sample_layer(layer, group.space, group.frame, 0.) else {
            continue;
        };
        if sample.opacity == 0. {
            continue;
        }
        let Some(content) = content_in_scope(layer, sample.frame, scope_clock) else {
            continue;
        };
        match content.as_ref() {
            Content::Group { children } | Content::TransformGroup { children } => {
                if !collect_group_bounds(
                    children,
                    &sample,
                    target_space,
                    scope_clock,
                    assets,
                    extents,
                )? {
                    return Ok(false);
                }
            }
            _ => {
                let Some(leaf) = evaluate_leaf(layer, &content, sample.frame, assets)? else {
                    return Ok(false);
                };
                if let Some(rect) = leaf.bounds() {
                    let points = corners(rect)
                        .map(|p| target_space.to_local(sample.space.to_composition(p)));
                    *extents = bounds_of(extents.iter().copied().flat_map(corners).chain(points));
                }
            }
        }
    }
    Ok(true)
}

fn find_owner(placements: &[Placement], owner: InputOwner) -> Option<&Placement> {
    placements.iter().find_map(|placement| {
        if placement.owner == Some(owner) {
            Some(placement)
        } else {
            find_owner(&placement.children, owner)
        }
    })
}

enum PickArea {
    /// A point, and the points around it at which a slender layer still counts
    /// as picked. `live` is false once an ancestor's mask has excluded the
    /// point itself and only the points around it are left.
    Point {
        at: Point,
        live: bool,
        near: Vec<Probe>,
    },
    Marquee(Vec<Point>),
}

/// A point a little way from the pointer, and one a target's width further
/// out in the same direction.
#[derive(Clone, Copy)]
struct Probe {
    at: Point,
    beyond: Point,
}

// TODO(editor): The frontmost layer wins. Decide how a second click reaches the
// layer beneath and when a click picks a group.
/// How far from a slender layer a pointer still picks it, in screen pixels,
/// and the width below which a layer counts as slender.
pub(super) const PICK_SLOP: f64 = 3.;
const SLENDER: f64 = 2. * PICK_SLOP;

/// The points to try around `at` when it misses, nearest first. `pixel` is the
/// size of a screen pixel in picture pixels.
fn probes(at: Point, pixel: f64) -> Vec<Probe> {
    let mut probes = Vec::with_capacity(16);
    for ring in [0.5, 1.] {
        let distance = PICK_SLOP * ring * pixel;
        for step in 0..8 {
            let (y, x) = (f64::from(step) * std::f64::consts::FRAC_PI_4).sin_cos();
            let reach = |length: f64| [at[0] + x * length, at[1] + y * length];
            probes.push(Probe {
                at: reach(distance),
                beyond: reach(distance + SLENDER * pixel),
            });
        }
    }
    probes
}

struct Picker<'a> {
    assets: GeometryAssets<'a>,
    front_only: bool,
    result: HitTest,
}

impl Picker<'_> {
    fn finished(&self) -> bool {
        self.result.indeterminate || self.front_only && !self.result.hits.is_empty()
    }

    fn report(&mut self, coverage: Coverage, occurrence: &str, path: &[usize]) {
        let target = || LayerRef {
            occurrence: occurrence.into(),
            layers: path.to_vec(),
        };
        match coverage {
            Coverage::Outside => {}
            Coverage::Inside => self.result.hits.push(target()),
            Coverage::Unknown => {
                self.result.indeterminate = true;
                self.result.obstruction = Some(target());
            }
        }
    }

    fn layers(
        &mut self,
        occurrence: &str,
        layers: &[Graphic],
        path: &mut Vec<usize>,
        space: LayerSpace,
        clock: u32,
        scope_clock: u32,
        area: &PickArea,
    ) -> Result<()> {
        for (index, layer) in layers.iter().enumerate().rev() {
            let Some(sample) = sample_layer(layer, space, clock, 0.) else {
                continue;
            };
            if sample.opacity == 0. {
                continue;
            }
            let Some(content) = content_in_scope(layer, sample.frame, scope_clock) else {
                continue;
            };

            path.push(index);
            match content.as_ref() {
                Content::Ncf {
                    scene,
                    fps,
                    standalone,
                } => {
                    use crate::render::ncf::PickArea as NcfArea;
                    let local = |point| sample.space.to_local(point);
                    let query = match area {
                        PickArea::Point { at, live: true, .. } => Some(NcfArea::Point(local(*at))),
                        PickArea::Point { .. } => None,
                        PickArea::Marquee(points) => {
                            let mut pen = Pen::default();
                            pen.polygon(points.iter().copied().map(local));
                            let marquee = pen.finish(Rule::NonZero);
                            Some(NcfArea::Region(nothing_picture::Outline::Trace(marquee)))
                        }
                    };
                    if let Some(query) = query {
                        let time = nothing_format::ncf::frame_time(scope_clock, fps.0, fps.1);
                        for elements in scene.pick(
                            self.assets.canvas,
                            &time,
                            *standalone,
                            query,
                            self.front_only,
                        )? {
                            self.report(Coverage::Inside, occurrence, &elements);
                        }
                    }
                }
                Content::TransformGroup { children } => {
                    self.layers(
                        occurrence,
                        children,
                        path,
                        sample.space,
                        sample.frame,
                        scope_clock,
                        area,
                    )?;
                }
                Content::Group { children } => {
                    let clip = sample_clip(
                        layer,
                        &sample,
                        scope_clock,
                        ([0; 2], self.assets.canvas),
                        self.assets.rasters,
                    )?;
                    let clipped;
                    let area = match area {
                        PickArea::Point { at, live, near }
                            if layer.underlay.is_none() && clip.constrained() =>
                        {
                            // The mask lets through the point, some of the points around it, or neither.
                            let live = *live && clip.contains(*at, self.assets)?;
                            let mut kept = Vec::with_capacity(near.len());
                            for probe in near {
                                if clip.contains(probe.at, self.assets)? {
                                    kept.push(*probe);
                                }
                            }
                            clipped = PickArea::Point {
                                at: *at,
                                live,
                                near: kept,
                            };
                            match &clipped {
                                PickArea::Point { live, near, .. } if *live || !near.is_empty() => {
                                    Some(&clipped)
                                }
                                _ => None,
                            }
                        }
                        PickArea::Marquee(polygon) if clip.constrained() => {
                            let polygon = clip.shape(polygon.clone());
                            let intersects = has_area(&polygon);
                            clipped = PickArea::Marquee(polygon);
                            intersects.then_some(&clipped)
                        }
                        _ => Some(area),
                    };
                    if let Some(area) = area {
                        if !uncertain_paint(layer) {
                            self.layers(
                                occurrence,
                                children,
                                path,
                                sample.space,
                                sample.frame,
                                scope_clock,
                                area,
                            )?;
                        } else if matches!(area, PickArea::Point { live: true, .. }) {
                            self.report(Coverage::Unknown, occurrence, path);
                        }
                    }
                }
                _ => {
                    let coverage =
                        self.leaf_coverage(layer, &content, &sample, scope_clock, area)?;
                    self.report(coverage, occurrence, path);
                }
            }
            path.pop();
            if self.finished() {
                break;
            }
        }
        Ok(())
    }

    fn leaf_coverage(
        &self,
        layer: &Graphic,
        content: &Content,
        sample: &LayerSample,
        scope_clock: u32,
        area: &PickArea,
    ) -> Result<Coverage> {
        // What cannot be known is reported for the point itself, not for the points around it.
        let exact = matches!(area, PickArea::Point { live: true, .. });
        if layer.underlay.is_some() && matches!(area, PickArea::Point { .. }) {
            // A shadow can extend beyond either the source or its clip.
            return Ok(if exact {
                Coverage::Unknown
            } else {
                Coverage::Outside
            });
        }
        let Some(leaf) = evaluate_leaf(layer, content, sample.frame, self.assets)? else {
            return Ok(if exact {
                Coverage::Unknown
            } else {
                Coverage::Outside
            });
        };
        let clip = sample_clip(layer, sample, scope_clock, leaf.raster, self.assets.rasters)?;
        match area {
            PickArea::Point { at, live, near } => {
                let covers =
                    |point| point_coverage(layer, content, &leaf, &clip, point, self.assets);
                if *live {
                    let coverage = covers(*at)?;
                    if !matches!(coverage, Coverage::Outside) {
                        return Ok(coverage);
                    }
                }
                // A near miss picks a slender layer: something is there a few
                // pixels away, and nothing a target's width beyond it. The edge
                // of a large shape fails the second test and stays exact.
                for probe in near {
                    if matches!(covers(probe.at)?, Coverage::Inside)
                        && matches!(covers(probe.beyond)?, Coverage::Outside)
                    {
                        return Ok(Coverage::Inside);
                    }
                }
                Ok(Coverage::Outside)
            }
            PickArea::Marquee(polygon) => {
                if uncertain_paint(layer) {
                    return Ok(Coverage::Outside);
                }
                let polygon = clip.shape(polygon.clone());
                let hit = leaf.regions().any(|region| {
                    has_area(&intersect_polygon(polygon.clone(), sample.space, region))
                });
                Ok(if hit {
                    Coverage::Inside
                } else {
                    Coverage::Outside
                })
            }
        }
    }

    fn scope(
        &mut self,
        layers: &[Graphic],
        placement: Option<&Placement>,
        space: LayerSpace,
        clock: u32,
        area: &PickArea,
    ) -> Result<()> {
        if layers.is_empty() || self.finished() {
            return Ok(());
        }
        if let Some(placement) = placement {
            self.layers(
                &placement.path,
                layers,
                &mut Vec::new(),
                space,
                clock,
                clock,
                area,
            )?;
        } else if matches!(area, PickArea::Point { .. }) {
            self.result.indeterminate = true;
        }
        Ok(())
    }
}

pub(super) fn hover_target(
    project: &Project,
    inspection: &Inspection,
    assets: GeometryAssets<'_>,
    frame: u32,
    point: Point,
    pixel: Option<f64>,
) -> Result<Option<LayerRef>> {
    Ok(point_hits(
        project,
        inspection,
        assets,
        frame,
        point,
        pixel,
        PickOrder::Leaf,
    )?
    .hits
    .into_iter()
    .next())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PickOrder {
    All,
    Leaf,
    Target,
}

/// With `pixel`, the size of a screen pixel in picture pixels, the pick comes
/// from a pointer and forgives a near miss of a slender layer. Without it the
/// point is taken exactly.
pub(super) fn point_hits(
    project: &Project,
    inspection: &Inspection,
    assets: GeometryAssets<'_>,
    frame: u32,
    point: Point,
    pixel: Option<f64>,
    order: PickOrder,
) -> Result<HitTest> {
    ensure!(
        point.into_iter().all(f64::is_finite),
        "pick point must be finite"
    );
    if point
        .into_iter()
        .zip(project.size)
        .any(|(p, limit)| p < 0. || p >= f64::from(limit))
    {
        return Ok(HitTest::default());
    }
    pick(
        project,
        inspection,
        assets,
        frame,
        &PickArea::Point {
            at: point,
            live: true,
            near: pixel.map_or_else(Vec::new, |pixel| probes(point, pixel)),
        },
        order,
    )
}

pub(super) fn marquee_hits(
    project: &Project,
    inspection: &Inspection,
    assets: GeometryAssets<'_>,
    frame: u32,
    area: Bounds,
) -> Result<Vec<LayerRef>> {
    if area[0] >= area[2] || area[1] >= area[3] {
        return Ok(Vec::new());
    }
    Ok(pick(
        project,
        inspection,
        assets,
        frame,
        &PickArea::Marquee(corners(area).to_vec()),
        PickOrder::All,
    )?
    .hits)
}

fn pick(
    project: &Project,
    inspection: &Inspection,
    assets: GeometryAssets<'_>,
    frame: u32,
    area: &PickArea,
    order: PickOrder,
) -> Result<HitTest> {
    let (shot, shot_clock) = project.shot_at(frame)?;
    let mut picker = Picker {
        assets,
        front_only: order != PickOrder::All,
        result: HitTest::default(),
    };
    if matches!(area, PickArea::Point { .. })
        && (!project.title.text.is_empty() || project.title.backplate.is_some())
        && project.request(frame)?.title_opacity[0] > 0
    {
        picker.result.indeterminate = true;
        return Ok(picker.result);
    }
    // The frame planner supplies the painter's active scopes and clocks.
    let overlays = project
        .overlays
        .iter()
        .enumerate()
        .filter(|(_, overlay)| overlay.enabled && overlay.local_frame(frame).is_some());
    let shot_index = project
        .shots
        .iter()
        .position(|p| std::ptr::eq(p, shot))
        .context("active shot missing")?;
    let owners = std::iter::once(Some(InputOwner::Shot(shot_index)))
        .chain(overlays.map(|(index, _)| Some(InputOwner::Overlay(index))))
        .chain(std::iter::once(None));
    let scopes: Vec<_> = owners
        .zip(project.paint_scopes(shot, shot_clock, frame))
        .collect();
    for (owner, (layers, clock)) in scopes.into_iter().rev() {
        if picker.finished() {
            break;
        }
        let placement = match owner {
            Some(owner) => find_owner(&inspection.placements, owner),
            None => inspection.placement("V2:graphics@0"),
        };
        picker.scope(
            layers,
            placement,
            root_space(project, owner, clock),
            clock,
            area,
        )?;
    }
    if let PickArea::Point { at, .. } = area
        && order != PickOrder::Leaf
        && picker.result.hits.is_empty()
        && !picker.result.indeterminate
        && shot.source.is_some()
        // When a drawable samples the plate, it owns where the footage appears.
        && !project.paint_scopes(shot, shot_clock, frame).any(|(layers, _)| uses_footage(layers))
    {
        let owner = InputOwner::Shot(shot_index);
        let [width, height] = project.size.map(f64::from);
        let local = root_space(project, Some(owner), shot_clock).to_local(*at);
        if contains([0., 0., width, height], local, 0.) {
            picker.result.fallback_placement = find_owner(&inspection.placements, owner)
                .filter(|placement| placement.enabled)
                .map(|placement| placement.path.clone());
        }
    }
    Ok(picker.result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AuthoringDocument, Engine,
        graphics::{PreparedRasterAssets, PreparedTextLayouts},
    };
    use std::fs;

    #[test]
    fn select_at_stops_before_a_failing_sample_behind_the_front_hit() -> Result<()> {
        let fixture = tempfile::tempdir()?;
        // A reference bounds the failing sample to the right half of the scene.
        fs::write(
            fixture.path().join("blocked.nothing"),
            r#"<scene width="32" height="32"><shape translate-x="1e300"><rect width="1" height="1"/></shape></scene>"#,
        )?;
        let scene = fixture.path().join("stack.nothing");
        fs::write(
            &scene,
            r##"<scene width="64" height="32" frame-rate="24">
  <sequence href="blocked.nothing" begin="0f" dur="1f" source-start="0s" translate-x="32"/>
  <shape><rect anchor-u="0" anchor-v="0" width="48" height="20"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape>
  <shape><rect anchor-u="0" anchor-v="0" width="40" height="15"/><fill><paint><solid color="#659CFFFF"/></paint></fill></shape>
</scene>"##,
        )?;
        let mut session = super::super::EditorSession::open(&scene)?;
        let target = |index| LayerRef {
            occurrence: "V1:scene@0".into(),
            layers: vec![index],
        };
        for pixel in [None, Some(1.)] {
            let stack = session.point_hits(0, [8., 8.], pixel, PickOrder::All)?;
            assert_eq!(stack.hits, [target(2), target(1)]);
            assert!(
                session
                    .point_hits(0, [36., 8.], pixel, PickOrder::All)
                    .is_err()
            );
            session.select_at(0, [36., 8.], pixel)?;
            assert_eq!(
                session.selections,
                [super::super::Target::Layer { layer: target(2) }]
            );
            assert!(session.select_at(0, [52., 8.], pixel).is_err());
        }

        // An effect on footage has unknown coverage. The stack reports it
        // behind a known hit, but it only blocks selection when in front.
        let mut project = session.project().clone();
        let mut obstruction = project.shots[0].graphics[0].clone();
        obstruction.content = Content::Footage { history: None };
        obstruction.blend = crate::graphics::Blend::DestinationOut;
        project.shots[0].graphics.insert(0, obstruction);
        let query = |project: &Project, order| {
            point_hits(
                project,
                session.inspection(),
                session.geometry_assets(),
                0,
                [8., 8.],
                None,
                order,
            )
        };
        let stack = query(&project, PickOrder::All)?;
        assert!(stack.indeterminate);
        assert_eq!(stack.hits, [target(2), target(1)]);
        let front = query(&project, PickOrder::Target)?;
        assert!(!front.indeterminate);
        assert_eq!(front.hits, [target(2)]);
        project.shots[0].graphics.reverse();
        let blocked = query(&project, PickOrder::Target)?;
        assert!(blocked.indeterminate && blocked.hits.is_empty());
        Ok(())
    }

    #[test]
    fn editor_rebinds_only_unchanged_ncf_branches_after_external_reload() -> Result<()> {
        let fixture = tempfile::tempdir()?;
        let scene = fixture.path().join("card.nothing");
        let source = r##"<scene width="32" height="24">
  <group><shape><rect anchor-u="0" anchor-v="0" width="8" height="6"/><fill><paint><solid color="#FF0000FF"/></paint></fill></shape></group>
  <shape><rect anchor-u="0" anchor-v="0" width="4" height="4"/><fill><paint><solid color="#0000FFFF"/></paint></fill></shape>
</scene>"##;
        fs::write(&scene, source)?;
        let mut session = crate::editor::EditorSession::open(&scene)?;
        let target = |layers| super::super::Target::Layer {
            layer: LayerRef {
                occurrence: "V1:scene@0".into(),
                layers,
            },
        };
        let nested = target(vec![0, 0]);
        let group = target(vec![0]);
        session.change_selection(vec![nested.clone(), group.clone()]);

        let formatted = source.replace("<group>", "<!-- Outside edit -->\n  <group>\n    ");
        fs::write(&scene, &formatted)?;
        assert_eq!(session.reload(false)?.state.selections, [nested, group]);

        let inserted = formatted.replace(
            "<group>",
            "<shape><rect anchor-u=\"0\" anchor-v=\"0\" width=\"1\" height=\"1\"/></shape><group>",
        );
        fs::write(&scene, inserted)?;
        assert!(session.reload(false)?.state.selections.is_empty());
        Ok(())
    }

    #[test]
    fn marquee_does_not_pick_empty_corners_of_a_rotated_bounds() {
        let diamond = [[10., 0.], [20., 10.], [10., 20.], [0., 10.]];
        let overlap = |bounds| {
            has_area(&intersect_polygon(
                diamond.to_vec(),
                LayerSpace::default(),
                bounds,
            ))
        };
        assert!(overlap([8., 8., 11., 11.]));
        assert!(!overlap([1., 1., 4., 4.]));
    }

    #[test]
    fn svg_mask_reads_the_accepted_alpha_after_source_removal() -> Result<()> {
        let fixture = tempfile::tempdir()?;
        fs::write(
            fixture.path().join("composition.timeline"),
            "composition fps 24/1 size 32x24\n[0,12) V1 shot.nothing\n",
        )?;
        let source = fixture.path().join("mask.svg");
        fs::write(
            &source,
            r##"<svg width="12" height="12"><path d="M0 0H6V12H0Z" fill="#ffffff"/></svg>"##,
        )?;
        fs::write(
            fixture.path().join("shot.nothing"),
            r##"<scene width="32" height="24">
  <shape><rect anchor-u="0" anchor-v="0" width="32" height="24"/><fill><paint><solid color="#FF0000FF"/></paint></fill></shape>
  <shape>
    <rect anchor-u="0" anchor-v="0" width="32" height="24"/><fill><paint><solid color="#00FF00FF"/></paint></fill>
    <mask type="alpha">
      <shape translate-x="8" translate-y="4">
        <rect anchor-u="0" anchor-v="0" width="12" height="12"/><fill><paint><image href="mask.svg"/></paint></fill>
      </shape>
    </mask>
  </shape>
</scene>"##,
        )?;
        let (document, inputs) = crate::project_watch::ProjectInputs::load(fixture.path())?;
        let inspection = document.inspection()?;
        let project = document.project;
        let assets = PreparedRasterAssets::prepare(&project, None, &inputs)?;
        fs::remove_file(source)?;
        let text = PreparedTextLayouts::default();
        let assets = GeometryAssets {
            rasters: &assets,
            text: &text,
            canvas: project.size,
            native: &NativeCoverageCache::default(),
        };

        for (point, expected) in [([9.5, 6.5], 1), ([16.5, 6.5], 0)] {
            let hits = point_hits(
                &project,
                &inspection,
                assets,
                3,
                point,
                None,
                PickOrder::All,
            )?;
            assert!(!hits.indeterminate);
            assert_eq!(
                hits.hits.first(),
                Some(&LayerRef {
                    occurrence: "V1:shot.nothing@0".into(),
                    layers: vec![expected],
                }),
            );
        }
        Ok(())
    }

    #[test]
    fn picks_masked_path_in_an_animated_group_on_each_occurrence_clock() -> Result<()> {
        let fixture = tempfile::tempdir()?;
        fs::write(
            fixture.path().join("composition.timeline"),
            "composition fps 24/1 size 64x48\n[0,12) V1 shot.nothing\n[12,24) V1 shot.nothing in 2\n",
        )?;
        fs::write(
            fixture.path().join("shot.nothing"),
            r##"<scene width="64" height="48" frame-rate="24">
  <shape><rect anchor-u="0" anchor-v="0" width="64" height="48"/><fill><paint><solid color="#FF0000FF"/></paint></fill></shape>
  <sequence begin="1f" dur="9f" source-start="0s">
    <group translate-x="24" translate-y="12" rotate="90">
      <shape translate-x="6" translate-y="8">
        <path d="M0 0H14V14H0Z"/><fill><paint><solid color="#00FF00FF"/></paint></fill>
        <mask type="geometry"><shape translate-x="2"><path d="M0 0H5V14H0Z"/></shape></mask>
      </shape>
      <animate attributeName="translate-x" fill="freeze">
        <key frame="0" value="24" ease="linear"/><key frame="8" value="40"/>
      </animate>
    </group>
  </sequence>
</scene>"##,
        )?;
        let document = AuthoringDocument::load(fixture.path(), None)?;
        let inspection = document.inspection()?;
        let project = document.project;
        let raster_assets = PreparedRasterAssets::default();
        let text = PreparedTextLayouts::default();
        let assets = GeometryAssets {
            rasters: &raster_assets,
            text: &text,
            canvas: project.size,
            native: &NativeCoverageCache::default(),
        };
        let mut engine = Engine::new(project.clone())?;

        for (frame, occurrence, local_frame, move_x) in [
            (3, "V1:shot.nothing@0", 3, 4.),
            (5, "V1:shot.nothing@0", 5, 8.),
            (17, "V1:shot.nothing@12", 7, 12.),
        ] {
            let front = LayerRef {
                occurrence: occurrence.into(),
                layers: vec![1, 0, 0],
            };
            let back = LayerRef {
                occurrence: occurrence.into(),
                layers: vec![0],
            };
            let outline = resolve(&project, &inspection, assets, frame, &front, None)?;
            assert_eq!(outline.visibility, Visibility::Visible);
            assert_eq!(outline.local_frame, Some(local_frame));
            for (actual, expected) in outline.visible_bounds().unwrap().into_iter().zip([
                2. + move_x,
                18.,
                16. + move_x,
                32.,
            ]) {
                assert!((actual - expected).abs() < 0.0001);
            }
            let picture = engine.render(frame)?;
            for (point, expected, color) in [
                ([11.5 + move_x, 22.5], front, [0, 255, 0]),
                ([11.5 + move_x, 28.5], back, [255, 0, 0]),
            ] {
                let hits = point_hits(
                    &project,
                    &inspection,
                    assets,
                    frame,
                    point,
                    None,
                    PickOrder::All,
                )?;
                assert_eq!(hits.hits.first(), Some(&expected));
                assert!(!hits.indeterminate);
                let i = 4 * (point[1] as usize * 64 + point[0] as usize);
                assert_eq!(picture.rgba[i..i + 3], color);
            }
        }
        let inactive = resolve(
            &project,
            &inspection,
            assets,
            0,
            &LayerRef {
                occurrence: "V1:shot.nothing@0".into(),
                layers: vec![1, 0, 0],
            },
            None,
        )?;
        assert!(inactive.composition_quad.is_none());
        Ok(())
    }
}
