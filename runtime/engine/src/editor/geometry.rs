//! Where the layers of a film stand in its picture at one frame, and which of
//! them a point or a marquee meets. Scenes answer from the same numbers that
//! they are painted with.
mod outline;
mod polygon;

use crate::{
    Project,
    graphics::{Graphic, SampleTime, SceneLayer},
    inspect::{Inspection, Placement},
    project_watch::InputOwner,
    render::{
        affine::SampledTransform,
        ncf::{self, ArtworkPatch, EditorPose, Scene, Sight},
    },
};
use anyhow::{Context, Result, ensure};
use nothing_editor_hud::TransformBox;
use nothing_format::ncf::{ExactTime, UnqualifiedAttributes, frame_time, node_at};
use nothing_picture::{Pen, Place, Rule};
pub use outline::{Mark, Outline};
use polygon::{Bounds, Point, bounds_of, corners, cut};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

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
    /// It shows, and nothing says where, such as an imported 3D scene.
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
    /// What to draw to point the layer out: the part of its box that shows,
    /// and the marks of its kind.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outline: Option<Outline>,
}

impl LayerGeometry {
    pub(super) fn visible_outline(&self) -> Option<&Outline> {
        self.outline
            .as_ref()
            .filter(|outline| !outline.showing.is_empty() && self.visibility == Visibility::Visible)
    }

    pub(super) fn visible_bounds(&self) -> Option<[f64; 4]> {
        bounds_of(self.visible_outline()?.showing.iter().copied())
    }
}

pub(super) fn picture_bounds(points: impl IntoIterator<Item = [f64; 2]>) -> Option<[f64; 4]> {
    bounds_of(points)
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

/// What a row of the film shows, unless that is only a movie.
#[derive(Clone, Copy)]
enum Shown<'a> {
    Scene(&'a SceneLayer),
    /// An imported 3D scene is a single layer.
    Scene3d,
}

impl<'a> From<&'a Graphic> for Shown<'a> {
    fn from(graphic: &'a Graphic) -> Self {
        match graphic {
            Graphic::Scene(layer) => Self::Scene(layer),
            Graphic::Scene3d(_) => Self::Scene3d,
        }
    }
}

fn shown<'a>(project: &'a Project, placement: &Placement) -> Option<Shown<'a>> {
    match placement.owner? {
        InputOwner::Shot(index) => project.shots.get(index)?.graphic.as_ref().map(Shown::from),
        InputOwner::Overlay(index) => Some(Shown::Scene(&project.overlays.get(index)?.scene)),
        _ => None,
    }
}

pub fn layer_exists(project: &Project, inspection: &Inspection, layer: &LayerRef) -> bool {
    let placement = inspection.placement(&layer.occurrence);
    match placement.and_then(|placement| shown(project, placement)) {
        Some(Shown::Scene(shown)) => {
            !layer.layers.is_empty()
                && node_at(&shown.scene.document().xml(), &layer.layers).is_ok_and(|node| {
                    matches!(
                        node.tag_name().name(),
                        "shape" | "group" | "sequence" | "plane"
                    ) || (node.has_tag_name("camera")
                        && node.unqualified_attribute("projection") == Some("perspective"))
                })
        }
        Some(Shown::Scene3d) => layer.layers == [0],
        None => false,
    }
}

pub(super) struct NcfSample<'a> {
    pub scene: &'a Arc<Scene>,
    pub time: ExactTime,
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
    let Shown::Scene(shown) = shown(project, placement)? else {
        return None;
    };
    let clock = frame - start + placement.inpoint;
    Some(NcfSample {
        scene: &shown.scene,
        time: frame_time(clock, shown.fps.0, shown.fps.1),
        standalone: shown.standalone,
    })
}

pub(super) fn ncf_pose(
    project: &Project,
    inspection: &Inspection,
    frame: u32,
    layer: &LayerRef,
    pose: Option<&ArtworkPatch>,
) -> Result<Option<EditorPose>> {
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
fn sides(bounds: &nothing_picture::Bounds) -> Bounds {
    let ([left, top], [right, bottom]) = (bounds.min, bounds.max);
    [left, top, right, bottom]
}

/// Whether a reference finds the same layer in two films.
pub(super) fn retains_layer(
    before: (&Project, &Inspection),
    after: (&Project, &Inspection),
    layer: &LayerRef,
) -> bool {
    let find = |project, inspection: &Inspection| {
        let placement = inspection.placement(&layer.occurrence)?;
        shown(project, placement)
    };
    match (find(before.0, before.1), find(after.0, after.1)) {
        (Some(Shown::Scene(old)), Some(Shown::Scene(new))) => {
            old.scene.retains_layer(&new.scene, &layer.layers)
        }
        (Some(Shown::Scene3d), Some(Shown::Scene3d)) => layer.layers == [0],
        _ => false,
    }
}

/// Where a row stands in the picture. Only the camera of a shot moves it.
fn space(project: &Project, owner: InputOwner, clock: u32) -> SampledTransform {
    let camera = match owner {
        InputOwner::Shot(index) => project.shots[index].camera_at(clock),
        _ => None,
    };
    let time = SampleTime::at(clock, None, 0);
    camera
        .and_then(|camera| camera.affine(time, project.size))
        .unwrap_or(SampledTransform::IDENTITY)
}

pub(super) fn resolve(
    project: &Project,
    inspection: &Inspection,
    frame: u32,
    target: &LayerRef,
    pose: Option<&ArtworkPatch>,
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
    // The painter reads a placement from its in-point on, and so must its outline.
    let clock = frame - start + placement.inpoint;
    view.local_frame = Some(clock);
    if let Some(Shown::Scene3d) = shown(project, placement) {
        view.visibility = Visibility::Indeterminate;
        view.local_to_composition = Some([[1., 0., 0.], [0., 1., 0.]]);
        return Ok(view);
    }
    let Some(pose) = ncf_pose(project, inspection, frame, target, pose)? else {
        return Ok(view);
    };
    let quad = pose.bounds.corners().map(|corner| pose.sight.at(corner));
    let [Some(a), Some(b), Some(c), Some(d)] = quad else {
        return Ok(view);
    };
    let quad = [a, b, c, d];
    let [width, height] = project.size.map(f64::from);
    let window = [0., 0., width, height];
    let place = pose.sight.place();
    view.visibility = Visibility::Visible;
    view.local_bounds = Some(sides(&pose.bounds));
    view.local_to_composition = (!pose.sight.is_in_space()).then_some([place.across, place.down]);
    view.composition_quad = Some(quad);
    view.outline = Some(Outline {
        showing: cut(quad.to_vec(), window),
        marks: vec![],
        window: corners(window).to_vec(),
    });
    Ok(view)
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

#[derive(Clone, Copy)]
enum PickArea {
    Point(Point),
    Marquee(Bounds),
}

// TODO(editor): The frontmost layer wins. Decide how a second click reaches the
// layer beneath and when a click picks a group.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PickOrder {
    All,
    Leaf,
    Target,
}

pub(super) fn point_hits(
    project: &Project,
    inspection: &Inspection,
    frame: u32,
    point: Point,
    order: PickOrder,
) -> Result<HitTest> {
    ensure!(
        point.into_iter().all(f64::is_finite),
        "pick point must be finite"
    );
    if !is_within(point, project.size) {
        return Ok(HitTest::default());
    }
    pick(project, inspection, frame, PickArea::Point(point), order)
}

pub(super) fn marquee_hits(
    project: &Project,
    inspection: &Inspection,
    frame: u32,
    area: Bounds,
) -> Result<Vec<LayerRef>> {
    if area[0] >= area[2] || area[1] >= area[3] {
        return Ok(Vec::new());
    }
    let area = PickArea::Marquee(area);
    Ok(pick(project, inspection, frame, area, PickOrder::All)?.hits)
}

fn is_within(point: Point, size: [u32; 2]) -> bool {
    point
        .into_iter()
        .zip(size)
        .all(|(p, limit)| p >= 0. && p < f64::from(limit))
}

fn pick(
    project: &Project,
    inspection: &Inspection,
    frame: u32,
    area: PickArea,
    order: PickOrder,
) -> Result<HitTest> {
    let (shot, shot_clock) = project.shot_at(frame)?;
    let shot_index = project
        .shots
        .iter()
        .position(|p| std::ptr::eq(p, shot))
        .context("active shot missing")?;
    let shot_owner = InputOwner::Shot(shot_index);
    let shot_row = shot.graphic.iter();
    let shot_row = shot_row.map(|graphic| (shot_owner, Shown::from(graphic), shot_clock));
    let overlays = project
        .active_overlays(frame)
        .map(|(index, overlay, clock)| {
            let owner = InputOwner::Overlay(index);
            (owner, Shown::Scene(&overlay.scene), clock)
        });
    let rows: Vec<_> = shot_row.chain(overlays).collect();
    let mut found = HitTest::default();
    for (owner, shown, clock) in rows.into_iter().rev() {
        let placement = find_owner(&inspection.placements, owner)
            .context("nothing in the timeline shows this scene")?;
        let target = |layers| LayerRef {
            occurrence: placement.path.clone(),
            layers,
        };
        match (shown, area) {
            (Shown::Scene(shown), _) => {
                let space = space(project, owner, clock);
                let local = |point| space.unmap_point(point);
                let area = match area {
                    PickArea::Point(at) => ncf::PickArea::Point(local(at)),
                    PickArea::Marquee(bounds) => {
                        let mut pen = Pen::default();
                        pen.polygon(corners(bounds).map(local));
                        let marquee = pen.finish(Rule::NonZero);
                        ncf::PickArea::Region(nothing_picture::Outline::Trace(marquee))
                    }
                };
                let hits = shown.scene.pick(
                    project.size,
                    &frame_time(clock, shown.fps.0, shown.fps.1),
                    shown.standalone,
                    area,
                    order != PickOrder::All,
                )?;
                found.hits.extend(hits.into_iter().map(target));
            }
            // TODO(editor): Ask the spatial renderer for depth-aware object hits.
            (Shown::Scene3d, PickArea::Point(_)) => {
                found.indeterminate = true;
                found.obstruction = Some(target(vec![0]));
            }
            (Shown::Scene3d, PickArea::Marquee(_)) => {}
        }
        if found.indeterminate || order != PickOrder::All && !found.hits.is_empty() {
            break;
        }
    }
    if let PickArea::Point(at) = area
        && order != PickOrder::Leaf
        && found.hits.is_empty()
        && !found.indeterminate
        && shot.source.is_some()
        && is_within(
            space(project, shot_owner, shot_clock).unmap_point(at),
            project.size,
        )
    {
        found.fallback_placement = find_owner(&inspection.placements, shot_owner)
            .filter(|placement| placement.enabled)
            .map(|placement| placement.path.clone());
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AuthoringDocument, Engine,
        camera::Camera,
        editor::EditorSession,
        graphics::{AnimatedScalar, Scene3d},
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
        let mut session = EditorSession::open(&scene)?;
        let target = |index| LayerRef {
            occurrence: "V1:scene@0".into(),
            layers: vec![index],
        };
        let stack = session.point_hits(0, [8., 8.], PickOrder::All)?;
        assert_eq!(stack.hits, [target(2), target(1)]);
        assert!(session.point_hits(0, [36., 8.], PickOrder::All).is_err());
        session.select_at(0, [36., 8.])?;
        assert_eq!(
            session.selections,
            [super::super::Target::Layer { layer: target(2) }]
        );
        assert!(session.select_at(0, [52., 8.]).is_err());
        Ok(())
    }

    /// Nothing says yet where its objects are, so what lies behind it can't be
    /// picked, and what lies in front can.
    #[test]
    fn an_imported_3d_scene_only_hides_what_lies_behind_it() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let film = folder.path().join("composition.timeline");
        fs::write(
            &film,
            "composition fps 24/1 size 64x32\n[0,2) V1 back.nothing\n[0,2) V2 front.nothing\n",
        )?;
        let layer = |x| {
            format!(
                r##"<scene width="64" height="32"><shape><rect anchor-u="0" anchor-v="0" offset-x="{x}" width="32" height="32"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape></scene>"##
            )
        };
        fs::write(folder.path().join("back.nothing"), layer(0))?;
        fs::write(folder.path().join("front.nothing"), layer(16))?;
        let AuthoringDocument { mut project, .. } = AuthoringDocument::load(&film, None)?;
        let inspection = AuthoringDocument::load(&film, None)?.inspection()?;
        let [back, front] = ["V1:back.nothing@0", "V2:front.nothing@0"].map(|row| LayerRef {
            occurrence: row.into(),
            layers: vec![0],
        });
        let hits =
            |project: &Project, x, order| point_hits(project, &inspection, 0, [x, 16.], order);
        assert_eq!(
            hits(&project, 24., PickOrder::All)?.hits,
            [front.clone(), back.clone()]
        );

        let imported = Scene3d {
            pixels_per_meter: 1f32.try_into()?,
            ..Default::default()
        };
        project.shots[0].graphic = Some(Graphic::Scene3d(Box::new(imported)));
        let both = hits(&project, 24., PickOrder::All)?;
        assert_eq!(both.hits, std::slice::from_ref(&front));
        assert!(both.indeterminate);
        assert_eq!(both.obstruction, Some(back.clone()));
        let picked = hits(&project, 24., PickOrder::Target)?;
        assert_eq!(picked.hits, std::slice::from_ref(&front));
        assert!(!picked.indeterminate);
        let blocked = hits(&project, 8., PickOrder::Target)?;
        assert!(blocked.indeterminate && blocked.hits.is_empty());
        let area = [0., 0., 64., 32.];
        assert_eq!(marquee_hits(&project, &inspection, 0, area)?, [front]);

        assert!(layer_exists(&project, &inspection, &back));
        let view = resolve(&project, &inspection, 1, &back, None)?;
        assert_eq!(view.visibility, Visibility::Indeterminate);
        assert_eq!(view.local_frame, Some(1));
        assert!(view.outline.is_none());
        Ok(())
    }

    /// The camera of a shot moves what it shows, and the pointer has to follow.
    #[test]
    fn a_shot_is_picked_where_its_camera_shows_it() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let film = folder.path().join("composition.timeline");
        fs::write(
            &film,
            "composition fps 24/1 size 64x32\n[0,2) V1 card.nothing\n",
        )?;
        fs::write(
            folder.path().join("card.nothing"),
            r##"<scene width="64" height="32"><shape><rect anchor-u="0" anchor-v="0" width="16" height="8"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape></scene>"##,
        )?;
        let document = AuthoringDocument::load(&film, None)?;
        let inspection = document.inspection()?;
        let mut project = document.project;
        let value = |value: f32| {
            value
                .try_into()
                .map(|value| Some(AnimatedScalar::Value(value)))
        };
        project.shots[0].cameras = vec![Camera::Orthographic {
            id: "close".into(),
            center_x: value(8.)?,
            center_y: value(4.)?,
            zoom: value(2.)?,
            roll: None,
        }];
        project.shots[0].camera = Some("close".into());
        let picture = Engine::new(project.clone())?.render(0)?;
        for (point, shows) in [([18., 9.], true), ([46., 22.], true), ([14., 16.], false)] {
            let hits = point_hits(&project, &inspection, 0, point, PickOrder::All)?.hits;
            assert_eq!(!hits.is_empty(), shows, "{point:?}");
            let at = 4 * (point[1] as usize * 64 + point[0] as usize);
            assert_eq!(picture.rgba[at] == 255, shows, "{point:?}");
        }
        let beside = [0., 0., 15., 32.];
        assert!(marquee_hits(&project, &inspection, 0, beside)?.is_empty());
        let over = [0., 0., 17., 32.];
        assert_eq!(marquee_hits(&project, &inspection, 0, over)?.len(), 1);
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
        let mut session = EditorSession::open(&scene)?;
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
    fn a_marquee_does_not_pick_a_turned_layer_by_its_empty_corners() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let scene = folder.path().join("diamond.nothing");
        fs::write(
            &scene,
            r##"<scene width="32" height="32"><shape translate-x="16" translate-y="16" rotate="45"><rect width="20" height="20"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape></scene>"##,
        )?;
        let document = AuthoringDocument::load(&scene, None)?;
        let inspection = document.inspection()?;
        let hits = |area| marquee_hits(&document.project, &inspection, 0, area);
        assert_eq!(hits([14., 14., 18., 18.])?.len(), 1);
        assert_eq!(hits([4., 14., 8., 18.])?.len(), 1);
        assert!(hits([3., 3., 7., 7.])?.is_empty());
        Ok(())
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
        let document = AuthoringDocument::load(fixture.path(), None)?;
        let inspection = document.inspection()?;
        let project = document.project;
        fs::remove_file(source)?;

        for (point, expected) in [([9.5, 6.5], 1), ([16.5, 6.5], 0)] {
            let hits = point_hits(&project, &inspection, 3, point, PickOrder::All)?;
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
            let outline = resolve(&project, &inspection, frame, &front, None)?;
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
                let hits = point_hits(&project, &inspection, frame, point, PickOrder::All)?;
                assert_eq!(hits.hits.first(), Some(&expected));
                assert!(!hits.indeterminate);
                let i = 4 * (point[1] as usize * 64 + point[0] as usize);
                assert_eq!(picture.rgba[i..i + 3], color);
            }
        }
        let inactive = resolve(
            &project,
            &inspection,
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
