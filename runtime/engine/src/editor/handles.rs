//! Picture-space transform gestures and NCF pose writeback.
use super::{
    Bookmark, EditResult, EditorError, EditorSession, EditorState, LayerRef, PointTool, Target,
    boxed_resize::{BoxedResize, ResizeMode},
    geometry,
    ncf::{KeyedMove, NcfDocuments, PoseWrite, points::PivotEdit, top_drawable_index},
    preview::ArtworkPreview,
    screen_pixel,
    transform::{Affine, Values},
};
use crate::{
    host::Viewer,
    render::ncf::{ArtworkPatch, POSE_ATTRIBUTES},
};
use nothing_editor_hud::{
    ControlKind, ResizeDrag, SnapGuide, SnapTargets, TransformBox, TransformCapabilities,
    TransformControls,
};
use nothing_format::ncf::{ExactTime, UnqualifiedAttributes, node_at};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum HandleKind {
    Move,
    Rotate,
    Scale,
    ResizeGeometry,
    EditPivot,
}

/// What a pointer would hold at a point of the picture.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Handle {
    pub kind: HandleKind,
    /// The side or corner of the layer's box: −1, 0 or 1 on each of its axes.
    pub edge: [i8; 2],
    /// The direction the handle is pulled on screen, in degrees clockwise
    /// from the right: along the layer's own axis for a side, and between its
    /// two axes for a corner. A host picks its cursor from it.
    pub angle: f64,
}

/// A transform gesture in progress. The host draws the outline from this at
/// once, before the engine has answered the pointer's last step.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransformState {
    pub gesture: u64,
    pub sequence: u64,
    pub layer: LayerRef,
    /// Effective transform members, when the gesture targets several layers.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<LayerRef>,
    pub kind: HandleKind,
    pub edge: [i8; 2],
    /// Layer pixels to picture pixels for an affine gesture.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matrix: Option<[[f64; 3]; 2]>,
    /// The pointer when the gesture began, in picture pixels.
    pub from: [f64; 2],
    /// The point a turn goes about, in picture pixels.
    pub center: [f64; 2],
    /// The starting angle in degrees used for Shift rotation increments.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation_start: Option<f64>,
    /// For a scale, the point that stays and the point held, in layer pixels.
    pub anchor: [f64; 2],
    pub held: [f64; 2],
    pub scale_center: [f64; 2],
    /// Picture-space delta accepted for the matching HUD tile.
    pub preview_matrix: [[f64; 3]; 2],
    /// All values changed by the tentative pose at the held frame.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub preview_values: Vec<TransformPropertyValues>,
    pub has_snap_guides: bool,
    /// Half-open film-frame interval for the indicated scoped edit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub affected_frames: Option<[u32; 2]>,
}

/// Inspector values for one effective transform member, on its own clock.
#[derive(Clone, Debug, Serialize)]
pub struct TransformPropertyValues {
    pub layer: LayerRef,
    pub values: BTreeMap<&'static str, serde_json::Value>,
}

struct Subject {
    layer: LayerRef,
    file: PathBuf,
    byte: usize,
    top_drawable: usize,
    bounds: TransformBox,
    parent: Affine,
    values: Values,
    animated: [bool; 8],
    keyed_move: Option<KeyedMove>,
}

impl Subject {
    fn capabilities(&self) -> TransformCapabilities {
        let translate = !self.animated[0] && !self.animated[1];
        let orient = translate && self.animated[4..].iter().all(|&animated| !animated);
        TransformCapabilities {
            translate,
            resize: [orient; 2],
            rotate: orient,
        }
    }

    fn changes(&self, matrix: Affine) -> Result<BTreeMap<&'static str, f64>, EditorError> {
        let invalid = || {
            EditorError::new(
                "invalidTransform",
                "the NCF transform must keep a finite, invertible pose",
            )
        };
        if matrix == Affine::IDENTITY {
            return Ok(BTreeMap::new());
        }
        if matrix.rows().into_iter().flatten().any(|v| !v.is_finite()) || matrix.inverse().is_none()
        {
            return Err(invalid());
        }
        let next = self
            .values
            .edited(matrix, self.parent)
            .ok_or_else(invalid)?;
        let fields = |v: Values| {
            let [x, y] = v.position;
            let [px, py] = v.pivot;
            let [sx, sy] = v.scale;
            [x, y, px, py, v.rotation, v.skew, sx, sy]
        };
        let mut changes = BTreeMap::new();
        for (index, ((name, _), (old, new))) in POSE_ATTRIBUTES
            .into_iter()
            .zip(fields(self.values).into_iter().zip(fields(next)))
            .enumerate()
        {
            if !(new as f32).is_finite() {
                return Err(invalid());
            }
            if (old - new).abs() <= 1e-9 * old.abs().max(1.) {
                continue;
            }
            if self.animated[index] {
                return Err(EditorError::new(
                    "animatedTransform",
                    format!("{name} is animated. Edit its NCF keys to change the pose."),
                ));
            }
            changes.insert(name, new);
        }
        Ok(changes)
    }

    fn keyed_translation(
        &self,
        delta: [f64; 2],
    ) -> Result<BTreeMap<&'static str, f64>, EditorError> {
        let invalid = || {
            EditorError::new(
                "invalidTransform",
                "the NCF move needs a finite, invertible parent transform",
            )
        };
        let parent = Affine {
            e: 0.,
            f: 0.,
            ..self.parent
        };
        let local = parent.inverse().ok_or_else(invalid)?.apply(delta);
        let projected_units = [parent.a.hypot(parent.b), parent.c.hypot(parent.d)];
        // Accepted picture transforms are native f32 matrices. Avoid recording
        // a second axis for roundoff from an axis-aligned picture-space drag.
        let roundoff = f64::from(f32::EPSILON) * delta[0].hypot(delta[1]);
        let mut values = BTreeMap::new();
        for (i, name) in ["translate-x", "translate-y"].into_iter().enumerate() {
            let before = self.values.position[i];
            let value = (before + local[i]) as f32;
            if !value.is_finite() {
                return Err(invalid());
            }
            if local[i].abs() * projected_units[i] > roundoff && value != before as f32 {
                // Use the short decimal for the same native value the drag
                // previews. An f32-to-f64 cast would serialize its binary tail.
                values.insert(
                    name,
                    value.to_string().parse().expect("finite native decimal"),
                );
            }
        }
        Ok(values)
    }
}

struct Subjects {
    members: Vec<Subject>,
    bounds: TransformBox,
    capabilities: TransformCapabilities,
}

fn same_branch(parent: &Subject, child: &Subject) -> bool {
    parent.file == child.file && child.layer.layers.starts_with(&parent.layer.layers)
}

impl Subjects {
    fn rotation_center(&self) -> [f64; 2] {
        self.bounds.picture_point(if self.members.len() == 1 {
            self.members[0].values.pivot
        } else {
            self.bounds.anchor([0; 2])
        })
    }

    fn new(members: Vec<Subject>) -> Option<Self> {
        let mut effective = Vec::new();
        for member in members {
            if effective.iter().any(|other: &Subject| {
                other.layer.occurrence != member.layer.occurrence
                    && (same_branch(other, &member) || same_branch(&member, other))
            }) {
                // The sampled clocks or cameras can disagree about the one
                // edit both occurrences would write to these bytes.
                return None;
            }
            if effective.iter().any(|parent| same_branch(parent, &member)) {
                continue;
            }
            effective.retain(|child| !same_branch(&member, child));
            effective.push(member);
        }
        let first = effective.first()?;
        let bounds = if effective.len() == 1 {
            first.bounds
        } else {
            TransformBox::new(
                geometry::picture_bounds(effective.iter().flat_map(|member| member.bounds.quad()))?,
                Affine::IDENTITY.rows(),
            )
        };
        let mut capabilities = TransformCapabilities::FULL;
        for member in &effective {
            let holds = member.capabilities();
            capabilities.translate &= holds.translate;
            capabilities.rotate &= holds.rotate;
            for (axis, resize) in capabilities.resize.iter_mut().enumerate() {
                *resize &= holds.resize[axis];
            }
        }
        if effective.len() == 1 && first.keyed_move.is_some() {
            capabilities.translate = true;
        }
        Some(Self {
            members: effective,
            bounds,
            capabilities,
        })
    }

    fn controls(&self, pixel: f64) -> Option<TransformControls> {
        TransformControls::new(&self.bounds, self.capabilities, pixel)
    }

    fn keyed_move(&self) -> Option<&KeyedMove> {
        let [subject] = self.members.as_slice() else {
            return None;
        };
        subject.keyed_move.as_ref()
    }
}

pub(super) struct SelectionChrome {
    pub envelope: Option<[[f64; 2]; 4]>,
    pub corners: Option<[[f64; 2]; 4]>,
}

pub(super) struct Gesture {
    frame: u32,
    state: TransformState,
    selection: Option<Subjects>,
    boxed: Option<BoxedResize>,
    pivot_edit: Option<PivotEdit>,
    before: Bookmark,
    pose: Arc<ArtworkPatch>,
    turned: f64,
    snap: Option<(SnapTargets, f64)>,
    guides: [Option<SnapGuide>; 2],
    preview: ArtworkPreview,
}

impl Gesture {
    fn keyed_move_time(&self) -> Option<&ExactTime> {
        if self.state.kind != HandleKind::Move {
            return None;
        }
        self.selection
            .as_ref()?
            .keyed_move()
            .map(|scope| &scope.time)
    }

    pub(super) fn preview_sequence(&self, frame: u32, gesture: u64) -> Option<u64> {
        (self.frame == frame && self.state.gesture == gesture).then_some(self.state.sequence)
    }

    pub(super) fn poll_preview(&mut self, viewer: &Viewer) {
        self.preview
            .poll(viewer, self.frame, self.state.sequence, &self.pose);
    }

    pub(super) fn preview(&mut self) -> &mut ArtworkPreview {
        &mut self.preview
    }

    pub(super) fn pose(&self, frame: u32) -> Option<&ArtworkPatch> {
        (self.frame == frame).then_some(&self.pose)
    }

    pub(super) fn hud_transform(&self, frame: u32) -> Option<super::hud::Transform> {
        (self.frame == frame).then_some(super::hud::Transform {
            gesture: self.state.gesture,
            sequence: self.state.sequence,
            matrix: self.state.preview_matrix,
        })
    }

    pub(super) fn state(&self) -> TransformState {
        self.state.clone()
    }

    pub(super) fn guides(&self, frame: u32) -> &[Option<SnapGuide>] {
        if self.frame == frame {
            &self.guides
        } else {
            &[]
        }
    }

    fn motion(
        &mut self,
        point: [f64; 2],
        constrain: bool,
        centered: bool,
    ) -> Option<(Affine, [Option<SnapGuide>; 2])> {
        let state = &self.state;
        let snap = self.snap.as_ref().map(|(targets, pixel)| (targets, *pixel));
        let mut delta = std::array::from_fn(|axis| point[axis] - state.from[axis]);
        let mut guides = [None; 2];
        if delta == [0.; 2] && (state.kind != HandleKind::Rotate || self.turned.abs() < 180.) {
            return Some((Affine::IDENTITY, guides));
        }
        let matrix = match state.kind {
            HandleKind::Move => {
                let mut axes = [true; 2];
                if constrain {
                    let axis = usize::from(delta[0].abs() >= delta[1].abs());
                    delta[axis] = 0.;
                    axes[axis] = false;
                }
                if let Some((targets, pixel)) = snap.filter(|_| delta != [0.; 2]) {
                    let bounds = geometry::picture_bounds(self.selection.as_ref()?.bounds.quad())?;
                    let result = targets.translate(bounds, delta, axes, pixel);
                    delta = result.delta;
                    guides = result.guides;
                }
                Affine::translation(delta)
            }
            HandleKind::Rotate => {
                let heading = |[x, y]: [f64; 2]| {
                    (y - state.center[1])
                        .atan2(x - state.center[0])
                        .to_degrees()
                };
                let angle = heading(point) - heading(state.from);
                self.turned = angle + 360. * ((self.turned - angle) / 360.).round();
                let start = state.rotation_start.unwrap_or_default();
                let angle = if constrain {
                    ((start + self.turned) / 15.).round() * 15. - start
                } else {
                    self.turned
                };
                Affine::rotation(angle, state.center)
            }
            HandleKind::ResizeGeometry | HandleKind::EditPivot => return None,
            HandleKind::Scale => {
                let resized = ResizeDrag {
                    matrix: state.matrix?,
                    edge: state.edge,
                    anchor: state.anchor,
                    held: state.held,
                    center: state.scale_center,
                    bounds: self.selection.as_ref()?.bounds.local_bounds(),
                }
                .resize(delta, constrain, centered, snap)?;
                guides = resized.guides;
                let scale = Affine::scale(resized.factors, resized.anchor);
                let pose = Affine::from_rows(state.matrix?);
                pose.after(scale).after(pose.inverse()?)
            }
        };
        Some((matrix, guides))
    }
}

fn point_is_finite(point: [f64; 2]) -> Result<(), EditorError> {
    if point.into_iter().all(f64::is_finite) {
        Ok(())
    } else {
        Err(EditorError::new(
            "invalidPoint",
            "pointer coordinates must be finite",
        ))
    }
}

impl EditorSession {
    fn transform_subject(
        &self,
        frame: u32,
        layer: &LayerRef,
        allow_keyed_move: bool,
    ) -> Result<Subject, EditorError> {
        let unavailable = || {
            EditorError::new(
                "notEditable",
                "the layer has no editable NCF pose at this frame",
            )
        };
        let document = self
            .ncf_document(&layer.occurrence)
            .ok_or_else(unavailable)?;
        let xml = document.xml();
        let owner = node_at(&xml, &layer.layers).map_err(EditorError::operation)?;
        let pose = geometry::ncf_pose(self.project(), self.inspection(), frame, layer, None)
            .map_err(EditorError::operation)?
            .ok_or_else(unavailable)?;
        if pose.matrix.has_perspective() {
            return Err(unavailable());
        }
        let [tx, ty, px, py, rotation, skew, sx, sy] = pose.values;
        let r = pose.bounds;
        let parent = geometry::affine(&pose.parent);
        let animated = POSE_ATTRIBUTES.map(|(name, _)| {
            owner.children().any(|child| {
                child.has_tag_name("animate")
                    && child.unqualified_attribute("attributeName") == Some(name)
            })
        });
        let keyed_move =
            if allow_keyed_move && animated[..2].contains(&true) && parent.inverse().is_some() {
                self.keyed_move_scope(layer, document, owner, frame)
            } else {
                None
            };
        Ok(Subject {
            layer: layer.clone(),
            file: document.path().to_owned(),
            byte: owner.range().start,
            top_drawable: top_drawable_index(xml.root_element(), layer.layers[0]),
            bounds: TransformBox::new(
                [r.left, r.top, r.right, r.bottom].map(f64::from),
                geometry::affine(&pose.matrix).rows(),
            ),
            parent,
            values: Values {
                position: [tx, ty],
                pivot: [px, py],
                rotation,
                skew,
                scale: [sx, sy],
            },
            animated,
            keyed_move,
        })
    }

    fn transform_selection(&self, frame: u32, allow_keyed_move: bool) -> Option<Subjects> {
        let allow_keyed_move =
            allow_keyed_move && matches!(self.selections.as_slice(), [Target::Layer { .. }]);
        let members = self
            .selections
            .iter()
            .filter_map(|target| match target {
                Target::Layer { layer } => {
                    Some(self.transform_subject(frame, layer, allow_keyed_move))
                }
                _ => None,
            })
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        Subjects::new(members)
    }

    pub(super) fn can_move_selection(&self, frame: u32) -> bool {
        self.transform_selection(frame, true)
            .is_some_and(|selection| selection.capabilities.translate)
    }

    pub(super) fn shared_rotation_center(&self, frame: u32) -> Option<[f64; 2]> {
        if let Some(held) = self.transform.as_ref().filter(|held| held.frame == frame) {
            let selection = held.selection.as_ref()?;
            return Some({
                Affine::from_rows(held.state.preview_matrix).apply(selection.rotation_center())
            });
        }
        let selection = self.transform_selection(frame, false)?;
        Some(selection.rotation_center())
    }

    pub(super) fn transform_chrome(&self, frame: u32, pixel: f64) -> Option<SelectionChrome> {
        if self.resize_mode != ResizeMode::Scale
            && let Some(geometry) = self.boxed_resize(
                frame,
                self.transform
                    .as_ref()
                    .and_then(|gesture| gesture.pose(frame)),
            )
        {
            return Some(SelectionChrome {
                envelope: geometry.quad(),
                corners: geometry.corners(pixel),
            });
        }
        let sampled;
        let (selection, bounds) = if let Some(gesture) = self
            .transform
            .as_ref()
            .filter(|held| held.frame == frame && held.pivot_edit.is_none())
        {
            let selection = gesture.selection.as_ref()?;
            let bounds = selection.bounds;
            let picture = Affine::from_rows(gesture.state.preview_matrix);
            (
                selection,
                TransformBox::new(
                    bounds.local_bounds(),
                    picture
                        .after(Affine::from_rows(bounds.local_to_picture()))
                        .rows(),
                ),
            )
        } else {
            sampled = self.transform_selection(frame, false)?;
            (&sampled, sampled.bounds)
        };
        Some(SelectionChrome {
            envelope: (selection.members.len() > 1).then(|| bounds.quad()),
            corners: (self.resize_mode == ResizeMode::Scale)
                .then(|| TransformControls::new(&bounds, selection.capabilities, pixel))
                .flatten()
                .and_then(|controls| controls.corner_marks()),
        })
    }

    pub(super) fn handle_at(
        &self,
        frame: u32,
        point: [f64; 2],
        pixel: Option<f64>,
    ) -> Result<Option<Handle>, EditorError> {
        self.frame_in_project(frame)?;
        point_is_finite(point)?;
        let pixel = screen_pixel(pixel)?.unwrap_or(1.);
        if self.point_tool == Some(PointTool::Pivot)
            && let Ok(edit) = self.pivot_edit(frame)
            && (point[0] - edit.center[0]).hypot(point[1] - edit.center[1]) <= 9. * pixel
        {
            return Ok(Some(Handle {
                kind: HandleKind::EditPivot,
                edge: [0; 2],
                angle: 0.,
            }));
        }
        if let Some(handle) = self
            .boxed_resize(frame, None)
            .and_then(|geometry| geometry.handle(point, pixel))
        {
            return Ok(Some(handle));
        }
        Ok(self
            .transform_selection(frame, true)
            .and_then(|mut selection| {
                if self.resize_mode != ResizeMode::Scale {
                    selection.capabilities.resize = [false; 2];
                }
                let control = selection.controls(pixel)?.hit(point)?;
                let kind = match control.kind {
                    ControlKind::Move => HandleKind::Move,
                    ControlKind::Rotate => HandleKind::Rotate,
                    ControlKind::Scale => HandleKind::Scale,
                };
                Some(Handle {
                    kind,
                    edge: control.edge,
                    angle: control.angle,
                })
            }))
    }

    pub(super) fn set_handle(&mut self, handle: Option<Handle>) {
        if self.handle != handle {
            self.handle = handle;
            self.hud_version += 1;
        }
    }

    pub(super) fn begin_transform(
        &mut self,
        frame: u32,
        point: [f64; 2],
        pixel: Option<f64>,
    ) -> Result<EditorState, EditorError> {
        self.no_placement_move()?;
        self.frame_in_project(frame)?;
        point_is_finite(point)?;
        screen_pixel(pixel)?;
        self.set_playhead(frame)?;
        self.reset_viewport_input();
        let before = self.selection_bookmark();
        let handle = self.handle_at(frame, point, pixel)?.or_else(|| {
            self.select_at(frame, point, pixel).ok()?;
            self.handle_at(frame, point, pixel)
                .ok()?
                .filter(|handle| handle.kind == HandleKind::Move)
        });
        if let Some(handle) = handle {
            self.begin_held_transform(frame, point, handle, before, None);
        } else {
            self.remember_selection(before);
        }
        Ok(self.state())
    }

    pub(super) fn begin_held_transform(
        &mut self,
        frame: u32,
        point: [f64; 2],
        handle: Handle,
        before: Bookmark,
        snap_pixel: Option<f64>,
    ) -> bool {
        let pivot_edit;
        let (selection, boxed, bounds, values, center, layer, layers) = if handle.kind
            == HandleKind::EditPivot
        {
            let Ok(target) = self.pivot_edit(frame) else {
                return false;
            };
            let result = (
                None,
                None,
                target.bounds,
                target.values,
                target.center,
                target.layer.clone(),
                vec![],
            );
            pivot_edit = Some(target);
            result
        } else if handle.kind == HandleKind::ResizeGeometry {
            pivot_edit = None;
            let Some(boxed) = self.boxed_resize(frame, None) else {
                return false;
            };
            let Some(center) = boxed.position([0; 2]) else {
                return false;
            };
            let (bounds, values, layer) = (boxed.bounds(), boxed.values, boxed.layer.clone());
            (None, Some(boxed), bounds, values, center, layer, vec![])
        } else {
            pivot_edit = None;
            let Some(selection) = self.transform_selection(frame, handle.kind == HandleKind::Move)
            else {
                return false;
            };
            if handle.kind == HandleKind::Move && !selection.capabilities.translate {
                return false;
            }
            let first = &selection.members[0];
            let (bounds, values, layer) = (selection.bounds, first.values, first.layer.clone());
            let multiple = selection.members.len() > 1;
            let center = selection.rotation_center();
            let layers = if multiple {
                selection
                    .members
                    .iter()
                    .map(|subject| subject.layer.clone())
                    .collect()
            } else {
                vec![]
            };
            (Some(selection), None, bounds, values, center, layer, layers)
        };
        let multiple = !layers.is_empty();
        let state = TransformState {
            gesture: self.hud_version + 1,
            sequence: 0,
            layer,
            layers,
            kind: handle.kind,
            edge: handle.edge,
            matrix: (boxed.as_ref().is_none_or(|shape| !shape.is_projected())
                && pivot_edit
                    .as_ref()
                    .is_none_or(|target| !target.world.has_perspective()))
            .then(|| bounds.local_to_picture()),
            from: point,
            center,
            rotation_start: (handle.kind == HandleKind::Rotate).then_some(if multiple {
                0.
            } else {
                values.rotation
            }),
            anchor: bounds.anchor(handle.edge.map(|axis| -axis)),
            held: bounds.anchor(handle.edge),
            scale_center: bounds.anchor([0; 2]),
            preview_matrix: Affine::IDENTITY.rows(),
            preview_values: vec![],
            has_snap_guides: false,
            affected_frames: boxed
                .as_ref()
                .map(|target| target.affected_frames)
                .or_else(|| {
                    selection
                        .as_ref()?
                        .keyed_move()
                        .map(|scope| scope.affected_frames)
                }),
        };
        let snap = snap_pixel
            .filter(|_| handle.kind != HandleKind::Rotate)
            .zip(selection.as_ref())
            .map(|(pixel, selection)| (self.snap_targets(frame, &selection.members), pixel));
        self.transform = Some(Gesture {
            frame,
            state,
            selection,
            boxed,
            pivot_edit,
            before,
            pose: Arc::default(),
            turned: 0.,
            snap,
            guides: [None; 2],
            preview: ArtworkPreview::default(),
        });
        self.set_handle(Some(handle));
        self.change_hover(None);
        self.hud_version += 1;
        true
    }

    fn snap_targets(&self, frame: u32, moving: &[Subject]) -> SnapTargets {
        let [width, height] = self.project().size.map(f64::from);
        let frame_bounds = [0., 0., width, height];
        let layers = geometry::marquee_hits(
            self.project(),
            self.inspection(),
            self.geometry_assets(),
            frame,
            frame_bounds,
        )
        .unwrap_or_default();
        let mut files = BTreeMap::new();
        let neighbors = layers.iter().filter_map(|layer| {
            let file = files
                .entry(layer.occurrence.as_str())
                .or_insert_with(|| self.ncf_document(&layer.occurrence).map(|doc| doc.path()));
            let affected = moving.iter().any(|subject| {
                let related = layer.layers.starts_with(&subject.layer.layers)
                    || subject.layer.layers.starts_with(&layer.layers);
                related
                    && (layer.occurrence == subject.layer.occurrence
                        || *file == Some(subject.file.as_path()))
            });
            if affected {
                return None;
            }
            self.geometry(frame, layer).ok()?.visible_bounds()
        });
        SnapTargets::new(frame_bounds, neighbors)
    }

    fn transform_pose(
        selection: &Subjects,
        matrix: Affine,
        keyed_time: Option<&ExactTime>,
    ) -> Result<(ArtworkPatch, Vec<TransformPropertyValues>), EditorError> {
        let mut pose = ArtworkPatch::default();
        let mut values = Vec::new();
        for subject in &selection.members {
            let changes = match keyed_time {
                Some(_) => subject.keyed_translation([matrix.e, matrix.f])?,
                None => subject.changes(matrix)?,
            };
            if changes.is_empty() {
                continue;
            }
            pose.add(
                &subject.file,
                subject.byte,
                subject.top_drawable,
                POSE_ATTRIBUTES.map(|(name, _)| changes.get(name).copied()),
            );
            if let Some(time) = keyed_time {
                pose.scope_to_time(&subject.file, time.clone());
            }
            values.push(TransformPropertyValues {
                layer: subject.layer.clone(),
                values: changes
                    .into_iter()
                    .map(|(key, value)| (key, value.into()))
                    .collect(),
            });
        }
        Ok((pose, values))
    }

    fn transform_draft(
        &self,
        values: &[TransformPropertyValues],
    ) -> Result<NcfDocuments, EditorError> {
        let mut drafts = NcfDocuments::new();
        for edit in values {
            let accepted = self
                .ncf_document(&edit.layer.occurrence)
                .expect("a transform subject has an accepted NCF document");
            let file = accepted.path();
            let document = drafts.get(file).unwrap_or(accepted);
            let written: Vec<_> = edit
                .values
                .iter()
                .map(|(&name, value)| {
                    let number = value.as_f64().expect("typed scalar pose");
                    (name, number.to_string())
                })
                .collect();
            let attributes: Vec<_> = written
                .iter()
                .map(|(name, value)| (*name, value.as_str()))
                .collect();
            let draft = document
                .edit_attributes(&edit.layer.layers, &attributes)
                .map_err(EditorError::operation)?;
            drafts.insert(file.to_owned(), draft);
        }
        Ok(drafts)
    }

    pub(super) fn apply_transform_step(
        &mut self,
        point: [f64; 2],
        constrain: bool,
        centered: bool,
    ) -> Result<(), EditorError> {
        point_is_finite(point)?;
        let mut gesture = self.transform.take().ok_or_else(no_gesture)?;
        let update = (|| {
            if let Some(target) = &gesture.pivot_edit {
                let delta = std::array::from_fn(|i| point[i] - gesture.state.from[i]);
                let edit = target.drag(delta)?;
                let previous = gesture.state.preview_values.first();
                if previous.map(|edit| &edit.values) != Some(&edit.values)
                    && (previous.is_some() || !edit.values.is_empty())
                {
                    gesture.pose = Arc::new(target.patch(&edit));
                    gesture.state.preview_values = (!edit.values.is_empty())
                        .then_some(edit)
                        .into_iter()
                        .collect();
                    gesture.state.sequence += 1;
                    self.hud_version += 1;
                }
                return Ok(());
            }
            if let Some(boxed) = &gesture.boxed {
                let delta = std::array::from_fn(|i| point[i] - gesture.state.from[i]);
                let Ok(edit) = boxed.edit(gesture.state.edge, delta, constrain, centered) else {
                    return Ok(());
                };
                let previous = gesture.state.preview_values.first();
                if previous.map(|edit| &edit.values) != Some(&edit.values)
                    && (previous.is_some() || !edit.values.is_empty())
                {
                    let patch = boxed.patch(&edit);
                    if boxed.is_projected()
                        && !edit.values.is_empty()
                        && geometry::ncf_pose(
                            self.project(),
                            self.inspection(),
                            gesture.frame,
                            &boxed.layer,
                            Some(&patch),
                        )
                        .map_err(EditorError::operation)?
                        .is_none()
                    {
                        return Ok(());
                    }
                    gesture.pose = Arc::new(patch);
                    gesture.state.preview_values = if edit.values.is_empty() {
                        vec![]
                    } else {
                        vec![edit]
                    };
                    gesture.state.sequence += 1;
                    self.hud_version += 1;
                }
                return Ok(());
            }
            let flat = || {
                EditorError::new(
                    "invalidTransform",
                    "the requested pose flattens the selection",
                )
            };
            let (matrix, guides) = gesture
                .motion(point, constrain, centered)
                .ok_or_else(flat)?;
            if matrix.inverse().is_none() {
                return Err(flat());
            }
            let changed_pose = gesture.state.preview_matrix != matrix.rows();
            if changed_pose {
                let (pose, values) = Self::transform_pose(
                    gesture.selection.as_ref().expect("transform subject"),
                    matrix,
                    gesture.keyed_move_time(),
                )?;
                gesture.pose = Arc::new(pose);
                gesture.state.preview_values = values;
                gesture.state.preview_matrix = matrix.rows();
                gesture.state.sequence += 1;
            }
            if changed_pose || gesture.guides != guides {
                gesture.guides = guides;
                gesture.state.has_snap_guides = guides.iter().any(Option::is_some);
                self.hud_version += 1;
            }
            Ok(())
        })();
        self.transform = Some(gesture);
        update
    }

    pub(super) fn update_transform(
        &mut self,
        point: [f64; 2],
        constrain: bool,
    ) -> Result<(), EditorError> {
        self.apply_transform_step(point, constrain, false)?;
        self.poll_transform_preview();
        Ok(())
    }

    pub(super) fn finish_transform(&mut self) -> Result<EditResult, EditorError> {
        let gesture = self.transform.take().ok_or_else(no_gesture)?;
        self.set_handle(None);
        self.hud_version += 1;
        let write = gesture
            .boxed
            .as_ref()
            .map(|boxed| {
                if boxed.time.is_some() {
                    PoseWrite::GuardedAtPlayhead
                } else {
                    PoseWrite::Base
                }
            })
            .or_else(|| {
                gesture.pivot_edit.as_ref().map(|target| {
                    if target.time.is_some() {
                        PoseWrite::GuardedAtPlayhead
                    } else {
                        PoseWrite::Base
                    }
                })
            })
            .or_else(|| gesture.keyed_move_time().map(|_| PoseWrite::MoveAtPlayhead));
        let draft = match (write, gesture.state.preview_values.as_slice()) {
            (Some(write), [edit]) => self.scoped_transform_draft(edit, gesture.frame, write),
            _ => self.transform_draft(&gesture.state.preview_values),
        };
        let result =
            draft.and_then(|draft| self.commit_ncf_documents(&draft, gesture.before.clone()));
        if result.is_err() {
            self.restore_selection(&gesture.before);
        }
        result.map(|mut result| {
            result.transform_values = gesture.state.preview_values;
            result
        })
    }

    pub(super) fn discard_transform(&mut self) -> bool {
        let Some(gesture) = self.transform.take() else {
            return false;
        };
        self.restore_selection(&gesture.before);
        self.set_handle(None);
        self.hud_version += 1;
        true
    }

    pub(super) fn cancel_transform(&mut self) -> Result<EditResult, EditorError> {
        if !self.discard_transform() {
            return Err(no_gesture());
        }
        Ok(self.result(None))
    }

    pub(super) fn transform_layer(
        &mut self,
        frame: u32,
        layer: &LayerRef,
        matrix: Affine,
    ) -> Result<EditResult, EditorError> {
        self.frame_in_project(frame)?;
        let subject = self.transform_subject(frame, layer, false)?;
        let selection = Subjects::new(vec![subject]).expect("a single subject");
        self.apply_transform(&selection, matrix)
    }

    pub(super) fn nudge_selection(
        &mut self,
        frame: u32,
        delta: [f64; 2],
    ) -> Result<EditResult, EditorError> {
        self.frame_in_project(frame)?;
        point_is_finite(delta)?;
        let Some(selection) = self.transform_selection(frame, false) else {
            return Ok(self.result(None));
        };
        self.apply_transform(&selection, Affine::translation(delta))
    }

    fn apply_transform(
        &mut self,
        selection: &Subjects,
        matrix: Affine,
    ) -> Result<EditResult, EditorError> {
        let (_, values) = Self::transform_pose(selection, matrix, None)?;
        let draft = self.transform_draft(&values)?;
        let (_, before) = self.edit_baseline();
        let mut result = self.commit_ncf_documents(&draft, before)?;
        result.transform_values = values;
        Ok(result)
    }

    pub(super) fn poll_transform_preview(&mut self) {
        if let Some(gesture) = &mut self.transform {
            gesture.poll_preview(&self.viewer);
        }
    }
}

fn no_gesture() -> EditorError {
    EditorError::new("noGesture", "no transform is active")
}
