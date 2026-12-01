//! Moving, turning and scaling a selection by its handles in the picture.
//!
//! A gesture is a change to the matrix a layer is drawn through. What it writes
//! is the layer's five values in its artwork file, and only the ones that moved.
//! A value that is keyed takes the change as a key at the playhead.
use super::{
    Bookmark, Draft, EditResult, EditorError, EditorSession, EditorState, LayerGeometry, LayerRef,
    Target, geometry,
    properties::{ValueEdits, ValueTransaction, edit_at},
    transform::{Affine, Values},
    transform_preview::PoseSource,
};
use crate::{
    Frame, RevisionChange,
    model::{Address, Authored, Edit, Node, PropertyId, Value, property},
    project::{
        Drafts, artwork,
        transform_patch::{LayerPose, LayerTarget, TransformPatch},
    },
};
use n4_editor_hud::{
    ControlKind, ResizeDrag, SnapGuide, SnapTargets, TransformBox, TransformCapabilities,
    TransformControls,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{Receiver, TryRecvError},
    },
};

/// What a gesture writes: a hundredth of a pixel, a hundredth of a degree and
/// four decimals of a scale.
const PLACE: f64 = 100.;
const ANGLE: f64 = 100.;
const FACTOR: f64 = 10_000.;
/// The painter cannot draw a layer at a scale of zero yet. A handle pulled
/// through its opposite side passes this close to it.
const THINNEST: f64 = 0.001;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum HandleKind {
    Move,
    Rotate,
    Scale,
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
    /// Layer pixels to picture pixels when the gesture began: two affine rows.
    pub matrix: [[f64; 3]; 2],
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
}

/// Inspector values for one effective transform member, on its own clock.
#[derive(Clone, Debug, Serialize)]
pub struct TransformPropertyValues {
    pub layer: LayerRef,
    pub values: BTreeMap<&'static str, serde_json::Value>,
}

pub(super) struct TransformGesture {
    /// The press-time selection and its authored transform values.
    selection: TransformSelection,
    pub(super) selection_before: Bookmark,
    /// The playhead when the gesture began.
    pub(super) frame: u32,
    revision: u64,
    /// The angle of the last step, so a turn past half way keeps going.
    turned: f64,
    /// The edits of the last step, which make the gesture so far.
    latest: Vec<Vec<Edit>>,
    sources: Vec<(Vec<LayerTarget>, PoseSource)>,
    pub(super) pose: TransformPatch,
    submitted: u64,
    picture: Option<(u64, Result<Frame, EditorError>)>,
    snap: Option<(SnapTargets, f64)>,
    pub(super) guides: [Option<SnapGuide>; 2],
    pub(super) state: TransformState,
}

impl TransformGesture {
    pub(super) fn state(&self) -> TransformState {
        TransformState {
            preview_values: self.property_values(),
            ..self.state.clone()
        }
    }

    fn property_values(&self) -> Vec<TransformPropertyValues> {
        self.selection
            .members
            .iter()
            .zip(&self.latest)
            .zip(&self.sources)
            .filter(|((_, edits), _)| !edits.is_empty())
            .map(|((subject, edits), (_, source))| TransformPropertyValues {
                layer: subject.layer.clone(),
                values: edits
                    .iter()
                    .map(|edit| {
                        let (id, value) = match edit {
                            Edit::Set {
                                property, value, ..
                            } => (*property, value.wire()),
                            Edit::Keys { property, keys, .. } => {
                                let at = keys
                                    .binary_search_by_key(&subject.local, |key| key.frame)
                                    .expect("a transform inserts a key at the held frame");
                                (*property, source.value_of_key(&keys[at]).wire())
                            }
                            _ => unreachable!("a transform writes values or keys"),
                        };
                        (property(id).name, value)
                    })
                    .collect(),
            })
            .collect()
    }

    /// What the gesture has done so far, as edits that can be made again.
    pub(super) fn pending(&self) -> Option<ValueTransaction> {
        self.selection.history(&self.latest)
    }

    fn sample(
        &self,
        project: &crate::Project,
        changes: &[Vec<Edit>],
    ) -> anyhow::Result<TransformPatch> {
        let mut targets = Vec::new();
        for ((owners, source), edits) in self.sources.iter().zip(changes) {
            if edits.is_empty() {
                continue;
            }
            let pose = source.pose(edits)?;
            targets.extend(owners.iter().cloned().map(|target| (target, pose.clone())));
        }
        TransformPatch::new(targets).with_anchors(project)
    }
}

/// One job per session, including an obsolete render finishing after cancel.
pub(super) struct PreviewWork {
    gesture: u64,
    sequence: u64,
    picture: Receiver<anyhow::Result<Frame>>,
}

/// A layer whose transform can be edited, with where it is written.
#[derive(Clone)]
struct Subject {
    layer: LayerRef,
    file: PathBuf,
    /// The layer as its file states it, and the frame of its clock in view.
    node: Node,
    local: u32,
    /// What the five values are at that frame.
    values: Values,
    /// The sampled geometry from which the HUD lays out the controls.
    transform_box: TransformBox,
    /// The parent's pixels to picture pixels.
    parent: Affine,
    capabilities: TransformCapabilities,
}

/// The authored subjects that can accept one picture-space change atomically.
/// A single member keeps its oriented box and its authored pivot.
struct TransformSelection {
    members: Vec<Subject>,
    bounds: TransformBox,
    rotation_center: [f64; 2],
    rotation_start: f64,
    capabilities: TransformCapabilities,
    shared: bool,
}

pub(super) struct SelectionChrome {
    pub envelope: Option<[[f64; 2]; 4]>,
    pub corners: Option<[[f64; 2]; 4]>,
}

struct Motion {
    picture: Affine,
    local_scale: Option<Affine>,
    turned: f64,
    guides: [Option<SnapGuide>; 2],
}

fn refused(reason: impl Into<String>) -> EditorError {
    EditorError::new("notTransformable", reason)
}

/// The value a layer has for `id` at `local` of its clock, or why its
/// handles cannot change it.
fn value(node: &Node, id: PropertyId, local: u32) -> Result<Value, EditorError> {
    match node.stated(id) {
        Some(crate::model::Stated::Held(reason)) => Err(refused(reason.clone())),
        Some(stated) => stated
            .at(local)
            .ok_or_else(|| refused("the layer's place cannot be read at this frame")),
        None => Err(refused("the layer has no place of its own")),
    }
}

fn pair(node: &Node, id: PropertyId, local: u32) -> Result<[f64; 2], EditorError> {
    match value(node, id, local)? {
        Value::Pair(pair) => Ok(pair),
        _ => Err(refused("the layer's place is not two numbers")),
    }
}

fn number(node: &Node, id: PropertyId, local: u32) -> Result<f64, EditorError> {
    match value(node, id, local)? {
        Value::Number(number) => Ok(number),
        _ => Err(refused("the layer's turn is not a number")),
    }
}

fn rounded(values: Values) -> Values {
    let to = |value: f64, unit: f64| (value * unit).round() / unit + 0.;
    Values {
        position: values.position.map(|v| to(v, PLACE)),
        pivot: values.pivot,
        rotation: to(values.rotation, ANGLE),
        skew: to(values.skew, ANGLE),
        scale: values.scale.map(|v| to(v, FACTOR)),
    }
}

/// Keep a scale off zero, on the side it came from.
fn thick(scale: f64, before: f64) -> f64 {
    if scale.abs() >= THINNEST {
        scale
    } else if scale < 0. || (scale == 0. && before < 0.) {
        -THINNEST
    } else {
        THINNEST
    }
}

impl Subject {
    fn from_sample(
        file: PathBuf,
        node: Node,
        geometry: &LayerGeometry,
    ) -> Result<Self, EditorError> {
        let (Some(rows), Some(bounds), Some(local)) = (
            geometry.local_to_composition,
            geometry.local_bounds,
            geometry.local_frame,
        ) else {
            return Err(refused("the layer does not show at this frame"));
        };
        let values = Values {
            position: pair(&node, PropertyId::Position, local)?,
            pivot: pair(&node, PropertyId::Pivot, local)?,
            rotation: number(&node, PropertyId::Rotation, local)?,
            skew: number(&node, PropertyId::Skew, local)?,
            scale: pair(&node, PropertyId::Scale, local)?,
        };
        let world = Affine::from_rows(rows);
        let parent = values
            .matrix()
            .inverse()
            .filter(|_| world.inverse().is_some())
            .map(|back| world.after(back))
            .ok_or_else(|| refused("the layer is flat at this frame"))?;
        // The current writer requires all five editable values. A visible
        // outline makes those edits available to the pointer.
        let capabilities = if geometry.visible_outline().is_some() {
            TransformCapabilities::FULL
        } else {
            TransformCapabilities::NONE
        };
        Ok(Self {
            layer: geometry.target.clone(),
            file,
            node,
            local,
            values,
            transform_box: TransformBox::new(bounds, rows),
            parent,
            capabilities,
        })
    }

    /// An edit for each value that differs from what the layer has at this
    /// frame. A keyed value takes a key there.
    fn changes(&self, next: Values) -> Vec<Edit> {
        let was = self.values;
        let differs = |a: f64, b: f64, unit: f64| (a - b).abs() * unit > 0.5;
        let set = |property, value| {
            let stated = self.node.stated(property).expect("the value was read");
            edit_at(&self.layer, property, stated, self.local, value)
        };
        let mut changes = Vec::new();
        if (0..2).any(|axis| differs(next.position[axis], was.position[axis], PLACE)) {
            changes.push(set(PropertyId::Position, Value::Pair(next.position)));
        }
        if differs(next.rotation, was.rotation, ANGLE) {
            changes.push(set(PropertyId::Rotation, Value::Number(next.rotation)));
        }
        if differs(next.skew, was.skew, ANGLE) {
            changes.push(set(PropertyId::Skew, Value::Number(next.skew)));
        }
        if (0..2).any(|axis| differs(next.scale[axis], was.scale[axis], FACTOR)) {
            changes.push(set(PropertyId::Scale, Value::Pair(next.scale)));
        }
        changes
    }
}

impl TransformSelection {
    fn new(members: Vec<Subject>) -> Result<Self, EditorError> {
        let first = members
            .first()
            .ok_or_else(|| refused("select layers to transform"))?;
        let shared = members.len() > 1;
        let (bounds, rotation_center, rotation_start) = if shared {
            let bounds = geometry::picture_bounds(
                members
                    .iter()
                    .flat_map(|subject| subject.transform_box.quad()),
            )
            .ok_or_else(|| refused("the selection has no transform bounds"))?;
            let bounds = TransformBox::new(bounds, Affine::IDENTITY.rows());
            (bounds, bounds.anchor([0, 0]), 0.)
        } else {
            (
                first.transform_box,
                first.transform_box.picture_point(first.values.pivot),
                first.values.rotation,
            )
        };
        let capabilities = members
            .iter()
            .fold(TransformCapabilities::FULL, |all, subject| {
                let next = subject.capabilities;
                TransformCapabilities {
                    translate: all.translate && next.translate,
                    resize: std::array::from_fn(|axis| all.resize[axis] && next.resize[axis]),
                    rotate: all.rotate && next.rotate,
                }
            });
        Ok(Self {
            members,
            bounds,
            rotation_center,
            rotation_start,
            capabilities,
            shared,
        })
    }

    fn controls(&self, pixel: f64) -> Option<TransformControls> {
        TransformControls::new(&self.bounds, self.capabilities, pixel)
    }

    fn history(&self, changes: &[Vec<Edit>]) -> Option<ValueTransaction> {
        let edits = self
            .members
            .iter()
            .zip(changes)
            .filter(|(_, edits)| !edits.is_empty())
            .map(|(subject, edits)| {
                ValueEdits::of(
                    subject.file.clone(),
                    &subject.layer,
                    &subject.node,
                    edits.clone(),
                )
            })
            .collect::<Option<Vec<_>>>()?;
        ValueTransaction::new(edits)
    }

    fn edits(&self, motion: &Motion, kind: HandleKind) -> Option<Vec<Vec<Edit>>> {
        if motion.picture == Affine::IDENTITY && motion.local_scale.is_none() {
            return Some(vec![Vec::new(); self.members.len()]);
        }
        self.members
            .iter()
            .map(|subject| {
                if kind == HandleKind::Move {
                    let back = subject.parent.inverse()?;
                    let [x, y] = subject.values.position;
                    let (dx, dy) = (motion.picture.e, motion.picture.f);
                    let position = [x + back.a * dx + back.c * dy, y + back.b * dx + back.d * dy];
                    return Some(
                        subject.changes(Values {
                            position: rounded(Values {
                                position,
                                ..subject.values
                            })
                            .position,
                            ..subject.values
                        }),
                    );
                }
                let next = if let Some(scale) = motion.local_scale {
                    subject.values.read(subject.values.matrix().after(scale))
                } else {
                    subject.values.edited(motion.picture, subject.parent)?
                };
                let mut next = rounded(next);
                for axis in 0..2 {
                    let before = subject.values.scale[axis];
                    if self.shared {
                        // An unrepresentable shared affine holds the last accepted
                        // edit rather than clamping members independently.
                        if next.scale[axis].abs() < before.abs().min(THINNEST) {
                            return None;
                        }
                    } else {
                        next.scale[axis] = thick(next.scale[axis], before);
                    }
                }
                Some(subject.changes(next))
            })
            .collect()
    }
}

impl EditorSession {
    fn subject(&self, frame: u32, layer: &LayerRef) -> Result<Subject, EditorError> {
        let (file, node) = self
            .authored_layer(layer)
            .map_err(|error| refused(error.message))?;
        Subject::from_sample(file, node, &self.geometry(frame, layer)?)
    }

    fn transform_selection(
        &self,
        frame: u32,
        sampled: Option<&[LayerGeometry]>,
    ) -> Result<TransformSelection, EditorError> {
        let picked = self
            .selections
            .iter()
            .map(|target| match target {
                Target::Layer { layer } => Ok(layer),
                _ => Err(refused("select only artwork layers to transform")),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let keys: HashSet<_> = picked
            .iter()
            .map(|layer| (layer.occurrence.as_str(), layer.layers.as_slice()))
            .collect();
        let mut files = BTreeMap::<PathBuf, Authored>::new();
        let mut members = Vec::with_capacity(picked.len());
        for (index, &layer) in picked.iter().enumerate() {
            // A selected ancestor already moves the descendants in this occurrence.
            if (1..layer.layers.len())
                .any(|len| keys.contains(&(layer.occurrence.as_str(), &layer.layers[..len])))
            {
                continue;
            }
            let (_, file) = self
                .artwork_of(layer)
                .map_err(|error| refused(error.message))?;
            let art = match files.entry(file.clone()) {
                std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::btree_map::Entry::Vacant(entry) => {
                    let bytes = self
                        .working
                        .get(&file)
                        .ok_or_else(|| refused("the artwork file is not part of the edit"))?;
                    entry.insert(artwork::read(bytes).map_err(EditorError::operation)?)
                }
            };
            let node = art
                .node(&Address::place(&layer.layers))
                .cloned()
                .ok_or_else(|| refused("unknown layer"))?;
            let resolved;
            let sample = if let Some(sampled) = sampled {
                &sampled[index]
            } else {
                resolved = self.geometry(frame, layer)?;
                &resolved
            };
            let subject = Subject::from_sample(file, node, sample)?;
            if subject.capabilities == TransformCapabilities::NONE {
                return Err(refused("a selected layer does not show at this frame"));
            }
            members.push(subject);
        }
        // Writes address authored nodes. Two occurrences can name the same
        // node, or an ancestor and descendant of the same artwork.
        let mut writes: Vec<_> = members
            .iter()
            .map(|subject| (&subject.file, subject.layer.layers.as_slice()))
            .collect();
        writes.sort_unstable();
        if writes
            .windows(2)
            .any(|pair| pair[0].0 == pair[1].0 && pair[1].1.starts_with(pair[0].1))
        {
            return Err(refused("selected occurrences overlap in the same artwork"));
        }
        TransformSelection::new(members)
    }

    /// The shared envelope and visible knobs in picture pixels.
    pub(super) fn selection_chrome(
        &self,
        frame: u32,
        sampled: &[LayerGeometry],
        pixel: f64,
    ) -> Option<SelectionChrome> {
        if let Some(gesture) = self
            .transform
            .as_ref()
            .filter(|gesture| gesture.frame == frame)
        {
            let bounds = if gesture.selection.shared {
                let bounds = &gesture.selection.bounds;
                let pose = Affine::from_rows(gesture.state.preview_matrix)
                    .after(Affine::from_rows(bounds.local_to_picture()));
                TransformBox::new(bounds.local_bounds(), pose.rows())
            } else {
                let geometry = sampled.first()?;
                geometry.visible_outline()?;
                TransformBox::new(geometry.local_bounds?, geometry.local_to_composition?)
            };
            let controls = TransformControls::new(&bounds, gesture.selection.capabilities, pixel);
            return Some(SelectionChrome {
                envelope: gesture.selection.shared.then(|| bounds.quad()),
                corners: controls.and_then(|controls| controls.corner_marks()),
            });
        }
        let selection = self.transform_selection(frame, Some(sampled)).ok()?;
        Some(SelectionChrome {
            envelope: selection.shared.then(|| selection.bounds.quad()),
            corners: selection
                .controls(pixel)
                .and_then(|controls| controls.corner_marks()),
        })
    }

    pub(super) fn can_move_selected(&self, frame: u32) -> bool {
        self.transform_selection(frame, None)
            .is_ok_and(|selection| selection.capabilities.translate)
    }

    /// What the pointer would hold of the selection. `pixel` is the size of
    /// one screen pixel in picture pixels.
    pub(super) fn handle_at(
        &self,
        frame: u32,
        point: [f64; 2],
        pixel: Option<f64>,
    ) -> Option<Handle> {
        let selection = self.transform_selection(frame, None).ok()?;
        let pixel = pixel
            .filter(|size| size.is_finite() && *size > 0.)
            .unwrap_or(1.);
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
    }

    pub(super) fn no_transform(&self) -> Result<(), EditorError> {
        if self.text_edit.is_some() {
            return Err(EditorError::new(
                "gestureActive",
                "finish or cancel the text edit first",
            ));
        }
        if self.transform.is_some() {
            return Err(EditorError::new(
                "gestureActive",
                "finish or cancel the transform first",
            ));
        }
        Ok(())
    }

    /// Hold what is under the pointer. A handle of the selection comes first.
    /// Otherwise the layer under the pointer is selected and held to be moved.
    /// Where nothing can be held the selection still follows the pointer, and
    /// the state reports no transform.
    pub(super) fn begin_transform(
        &mut self,
        frame: u32,
        point: [f64; 2],
        pixel: Option<f64>,
    ) -> Result<EditorState, EditorError> {
        self.no_placement_move()?;
        self.no_transform()?;
        self.frame_in_project(frame)?;
        self.reset_viewport_input();
        let selection_before = self.selection_bookmark();
        self.pointer = Some((frame, point, pixel));
        let held = self.handle_at(frame, point, pixel).or_else(|| {
            // A hit that cannot be told is no reason to refuse the pointer.
            self.select_at(frame, point, pixel).ok()?;
            self.handle_at(frame, point, pixel)
                .filter(|handle| handle.kind == HandleKind::Move)
        });
        let Some(handle) = held else {
            self.point_handle();
            self.remember_selection(selection_before);
            return Ok(self.state());
        };
        if let Err(error) =
            self.begin_held_transform(frame, point, pixel, handle, false, selection_before.clone())
        {
            self.restore_selection(&selection_before);
            return Err(error);
        }
        Ok(self.state())
    }

    /// Begin acting on a control the pointer router has already resolved.
    pub(super) fn begin_held_transform(
        &mut self,
        frame: u32,
        point: [f64; 2],
        pixel: Option<f64>,
        handle: Handle,
        snap: bool,
        selection_before: Bookmark,
    ) -> Result<(), EditorError> {
        self.no_placement_move()?;
        self.no_transform()?;
        self.frame_in_project(frame)?;
        let selection = self.transform_selection(frame, None)?;
        let sources = self.transform_sources(frame, &selection)?;
        let snap = (snap && handle.kind != HandleKind::Rotate).then(|| {
            (
                self.snap_targets(frame, &selection.members),
                pixel.unwrap_or(1.),
            )
        });
        if frame != self.frame {
            self.set_playhead(frame)?;
        }
        self.cancel_marquee();
        self.pointer = Some((frame, point, pixel));
        // The outline of what the pointer passed over would only be in the way.
        self.hover = None;
        let opposite = handle.edge.map(|side| -side);
        let transform_box = &selection.bounds;
        let state = TransformState {
            gesture: self.hud_version + 1,
            sequence: 0,
            layer: selection.members[0].layer.clone(),
            layers: if selection.shared {
                selection
                    .members
                    .iter()
                    .map(|subject| subject.layer.clone())
                    .collect()
            } else {
                Vec::new()
            },
            kind: handle.kind,
            edge: handle.edge,
            matrix: transform_box.local_to_picture(),
            from: point,
            center: selection.rotation_center,
            rotation_start: (handle.kind == HandleKind::Rotate).then_some(selection.rotation_start),
            anchor: transform_box.anchor(opposite),
            held: transform_box.anchor(handle.edge),
            scale_center: transform_box.anchor([0, 0]),
            preview_matrix: Affine::IDENTITY.rows(),
            preview_values: Vec::new(),
            has_snap_guides: false,
        };
        self.transform = Some(TransformGesture {
            latest: vec![Vec::new(); selection.members.len()],
            selection,
            selection_before,
            frame: self.frame,
            revision: self.viewer.snapshot.revision,
            turned: 0.,
            sources,
            pose: TransformPatch::default(),
            submitted: 0,
            picture: None,
            snap,
            guides: [None; 2],
            state,
        });
        self.set_handle(Some(handle));
        self.hud_version += 1;
        Ok(())
    }

    /// The artwork can be visible in more than one placement at the playhead.
    /// Resolve those aliases once against the accepted revision.
    fn transform_sources(
        &self,
        frame: u32,
        selection: &TransformSelection,
    ) -> Result<Vec<(Vec<LayerTarget>, PoseSource)>, EditorError> {
        let document = &self.viewer.snapshot.document;
        let mut uses = BTreeMap::<_, Vec<_>>::new();
        document.visit_artwork_uses(Some(frame), |file, owner| {
            uses.entry(file).or_default().push(owner);
        });

        selection
            .members
            .iter()
            .map(|subject| {
                let (key, _) = self.artwork_of(&subject.layer)?;
                let address = &subject.layer.layers;
                let targets: Vec<_> = uses
                    .get(subject.file.as_path())
                    .into_iter()
                    .flatten()
                    .map(|&owner| LayerTarget {
                        owner,
                        address: address.clone(),
                    })
                    .collect();
                let raw = document.detail_layer(&key, address);
                let graphic = targets
                    .first()
                    .and_then(|target| target.graphic(self.project()));
                let (Some(raw), Some(graphic)) = (raw, graphic) else {
                    return Err(refused(
                        "the layer's render target does not match its artwork",
                    ));
                };
                Ok((targets, PoseSource::new(LayerPose::of(graphic), raw)))
            })
            .collect()
    }

    /// Resolve the frame and neighboring visible bounds once, before the
    /// moving selection changes the sampled scene.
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
                .or_insert_with(|| self.artwork_of(layer).ok().map(|(_, file)| file));
            let affected = moving.iter().any(|subject| {
                let related = layer.layers.starts_with(&subject.layer.layers)
                    || subject.layer.layers.starts_with(&layer.layers);
                related
                    && (layer.occurrence == subject.layer.occurrence
                        || file.as_ref() == Some(&subject.file))
            });
            (!affected)
                .then(|| self.geometry(frame, layer).ok()?.visible_bounds())
                .flatten()
        });
        SnapTargets::new(frame_bounds, neighbors)
    }

    /// Resolve the gesture against its press-time geometry and snap targets.
    fn gesture_motion(
        gesture: &TransformGesture,
        point: [f64; 2],
        constrain: bool,
        centered: bool,
    ) -> Option<Motion> {
        let TransformGesture {
            selection, state, ..
        } = gesture;
        let snap = gesture
            .snap
            .as_ref()
            .map(|(targets, pixel)| (targets, *pixel));
        let mut turned = gesture.turned;
        let mut local_scale = None;
        let mut guides = [None; 2];
        let delta = [point[0] - state.from[0], point[1] - state.from[1]];
        if delta == [0.; 2] && state.kind != HandleKind::Rotate {
            return Some(Motion {
                picture: Affine::IDENTITY,
                local_scale,
                turned,
                guides,
            });
        }
        let picture = match state.kind {
            HandleKind::Move => {
                let mut by = delta;
                let mut axes = [true; 2];
                if constrain {
                    let axis = usize::from(by[0].abs() >= by[1].abs());
                    by[axis] = 0.;
                    axes[axis] = false;
                }
                if let Some((targets, pixel)) = snap.filter(|_| by != [0.; 2]) {
                    let bounds = geometry::picture_bounds(selection.bounds.quad())?;
                    let result = targets.translate(bounds, by, axes, pixel);
                    by = result.delta;
                    guides = result.guides;
                }
                Affine::translation(by)
            }
            HandleKind::Rotate => {
                let heading = |p: [f64; 2]| {
                    (p[1] - state.center[1])
                        .atan2(p[0] - state.center[0])
                        .to_degrees()
                };
                let angle = heading(point) - heading(state.from);
                // On the turn nearest the last step, so a drag past half way keeps going.
                turned = angle + 360. * ((turned - angle) / 360.).round();
                let mut by = turned;
                if constrain && by != 0. {
                    let start = selection.rotation_start;
                    by = ((start + by) / 15.).round() * 15. - start;
                }
                Affine::rotation(by, state.center)
            }
            HandleKind::Scale => {
                let resized = ResizeDrag {
                    matrix: state.matrix,
                    edge: state.edge,
                    anchor: state.anchor,
                    held: state.held,
                    center: state.scale_center,
                    bounds: selection.bounds.local_bounds(),
                }
                .resize(delta, constrain, centered, snap)?;
                let mut factors = resized.factors;
                for axis in 0..2 {
                    let scale = if selection.shared {
                        1.
                    } else {
                        selection.members[0].values.scale[axis]
                    };
                    let applied = scale * factors[axis];
                    let clamped = thick(applied, scale);
                    if clamped != applied {
                        factors[axis] = clamped / scale;
                    }
                }
                if factors == resized.factors {
                    guides = resized.guides;
                }
                let local = Affine::scale(factors, resized.anchor);
                if !selection.shared {
                    // Local scaling preserves the layer's angle and skew.
                    local_scale = Some(local);
                }
                let pose = Affine::from_rows(state.matrix);
                pose.after(local).after(pose.inverse()?)
            }
        };
        picture
            .rows()
            .into_iter()
            .flatten()
            .all(f64::is_finite)
            .then_some(Motion {
                picture,
                local_scale,
                turned,
                guides,
            })
    }

    /// Write every file in a private draft before the session accepts any
    /// part of the edit. Edits that share a file are applied together.
    fn transformed<'a>(
        origin: &Draft,
        changes: impl IntoIterator<Item = (&'a Subject, &'a [Edit])>,
    ) -> Result<Draft, EditorError> {
        let mut edits = BTreeMap::<&Path, Vec<Edit>>::new();
        for (subject, changes) in changes {
            if !changes.is_empty() {
                edits
                    .entry(&subject.file)
                    .or_default()
                    .extend_from_slice(changes);
            }
        }
        if edits.is_empty() {
            return Ok(Arc::clone(origin));
        }
        let mut files = Drafts::clone(origin);
        for (file, edits) in edits {
            let bytes = origin
                .get(file)
                .ok_or_else(|| refused("the artwork file is not part of the edit"))?;
            let text = artwork::apply(bytes, &edits).map_err(EditorError::operation)?;
            files.insert(file.to_path_buf(), text.into());
        }
        Ok(Arc::new(files))
    }

    pub(super) fn update_transform(
        &mut self,
        point: [f64; 2],
        constrain: bool,
    ) -> Result<EditResult, EditorError> {
        self.apply_transform_step(point, constrain, false)?;
        self.poll_transform_preview();
        Ok(self.result(None))
    }

    /// Evaluate pointer samples in order. Only the newest resulting pose waits
    /// on a picture once the host's input batch has been processed.
    pub(super) fn apply_transform_step(
        &mut self,
        point: [f64; 2],
        constrain: bool,
        centered: bool,
    ) -> Result<(), EditorError> {
        let Some(gesture) = &self.transform else {
            return Err(EditorError::new("noGesture", "no transform is active"));
        };
        if !point.iter().all(|v| v.is_finite()) {
            return Err(EditorError::new("invalidRequest", "point must be finite"));
        }
        let Some(motion) = Self::gesture_motion(gesture, point, constrain, centered) else {
            return Err(refused("the selection is flat at this frame"));
        };
        let Some(changes) = gesture.selection.edits(&motion, gesture.state.kind) else {
            return Ok(());
        };
        let pose = (changes != gesture.latest)
            .then(|| gesture.sample(self.project(), &changes))
            .transpose()
            .map_err(EditorError::operation)?;
        let gesture = self.transform.as_mut().expect("the pose keeps its gesture");
        gesture.turned = motion.turned;
        if let Some(pose) = pose {
            gesture.pose = pose;
            gesture.latest = changes;
            gesture.state.sequence += 1;
            gesture.state.preview_matrix = motion.picture.rows();
            self.hud_version += 1;
        }
        if gesture.guides != motion.guides {
            gesture.guides = motion.guides;
            gesture.state.has_snap_guides = motion.guides.iter().any(Option::is_some);
            self.hud_version += 1;
        }
        if let Some((_, at, _)) = &mut self.pointer {
            *at = point;
        }
        Ok(())
    }

    pub fn transform_preview_active(&self, revision: u64, frame: u32, gesture: u64) -> bool {
        self.transform.as_ref().is_some_and(|held| {
            held.revision == revision && held.frame == frame && held.state.gesture == gesture
        })
    }

    /// Advance the bounded render mailbox and return the newest completed pose
    /// after `after`. A newer input waiting for a render never hides this one.
    pub fn take_transform_preview(
        &mut self,
        revision: u64,
        frame: u32,
        gesture: u64,
        after: u64,
    ) -> Option<Result<(u64, Frame), EditorError>> {
        self.poll_transform_preview();
        if !self.transform_preview_active(revision, frame, gesture) {
            return None;
        }
        let held = self.transform.as_ref()?;
        let (sequence, picture) = held.picture.as_ref()?;
        if picture.is_err() && *sequence < held.state.sequence {
            return None;
        }
        (*sequence > after).then(|| picture.clone().map(|picture| (*sequence, picture)))
    }

    pub(super) fn poll_transform_preview(&mut self) {
        if self.transform.is_some() && self.text_preview_work.is_some() {
            self.poll_text_preview();
            if self.text_preview_work.is_some() {
                return;
            }
        }
        if let Some(work) = &self.preview_work {
            let picture = match work.picture.try_recv() {
                Ok(picture) => picture.map_err(EditorError::operation),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => Err(EditorError::new(
                    "operationFailed",
                    "the renderer dropped an artwork preview",
                )),
            };
            if let Some(held) = &mut self.transform
                && work.gesture == held.state.gesture
            {
                held.picture = Some((work.sequence, picture));
            }
            self.preview_work = None;
        }
        let Some(held) = &mut self.transform else {
            return;
        };
        let sequence = held.state.sequence;
        if held.submitted == sequence {
            return;
        }
        held.submitted = sequence;
        match self
            .viewer
            .request_artwork_preview(held.pose.clone(), held.frame)
        {
            Ok(picture) => {
                self.preview_work = Some(PreviewWork {
                    gesture: held.state.gesture,
                    sequence,
                    picture,
                })
            }
            Err(error) => held.picture = Some((sequence, Err(EditorError::operation(error)))),
        }
    }

    pub(super) fn finish_transform(&mut self) -> Result<EditResult, EditorError> {
        let Some(gesture) = self.transform.take() else {
            return Err(EditorError::new("noGesture", "no transform is active"));
        };
        self.reset_viewport_input();
        self.hud_version += 1;
        self.point_handle();
        let values = gesture.property_values();
        let transition = match self.commit_transform(
            &gesture.selection,
            &gesture.latest,
            gesture.frame,
            gesture.selection_before.clone(),
        ) {
            Err(error) if error.code == "outsideChange" => {
                // The file watcher may not have reported this edit yet. Give
                // reload the final held values so it can replay them together.
                self.transform = Some(gesture);
                let rebased = self.absorb();
                if rebased.is_err() {
                    self.cancel_transform()?;
                }
                return rebased;
            }
            Err(error) => {
                self.restore_selection(&gesture.selection_before);
                return Err(error);
            }
            Ok(transition) => transition,
        };
        if transition.is_none() {
            self.remember_selection(gesture.selection_before);
        }
        let mut result = self.result(transition);
        if result.change.is_some() {
            result.transform_values = values;
        }
        Ok(result)
    }

    pub(super) fn cancel_transform(&mut self) -> Result<EditResult, EditorError> {
        let Some(gesture) = self.transform.take() else {
            return Ok(self.result(None));
        };
        self.reset_viewport_input();
        self.restore_selection(&gesture.selection_before);
        self.hud_version += 1;
        self.point_handle();
        Ok(self.result(None))
    }

    /// Apply `matrix`, a change in the pixels of the picture, to one layer as
    /// one edit. This is the whole of a gesture without a pointer.
    pub(super) fn transform_layer(
        &mut self,
        frame: u32,
        layer: &LayerRef,
        matrix: [[f64; 3]; 2],
    ) -> Result<EditResult, EditorError> {
        if !matrix.iter().flatten().all(|v| v.is_finite()) {
            return Err(EditorError::new("invalidRequest", "matrix must be finite"));
        }
        self.frame_in_project(frame)?;
        let subject = self.subject(frame, layer)?;
        let edit = Affine::from_rows(matrix);
        let next = subject
            .values
            .edited(edit, subject.parent)
            .filter(|_| edit.inverse().is_some())
            .ok_or_else(|| {
                EditorError::new("invalidRequest", "matrix must not flatten the picture")
            })?;
        let mut next = rounded(next);
        for axis in 0..2 {
            next.scale[axis] = thick(next.scale[axis], subject.values.scale[axis]);
        }
        let changes = subject.changes(next);
        let selection = TransformSelection::new(vec![subject])?;
        self.reset_viewport_input();
        let transition = self.commit_transform(
            &selection,
            &[changes],
            self.frame,
            self.selection_bookmark(),
        )?;
        Ok(self.result(transition))
    }

    pub(super) fn nudge_selection(
        &mut self,
        frame: u32,
        delta: [f64; 2],
    ) -> Result<EditResult, EditorError> {
        self.no_placement_move()?;
        if self.viewport_gesture.is_some() {
            return Err(EditorError::new(
                "gestureActive",
                "finish or cancel the pointer gesture first",
            ));
        }
        self.frame_in_project(frame)?;
        if !delta.into_iter().all(f64::is_finite) {
            return Err(EditorError::new("invalidRequest", "delta must be finite"));
        }
        let selection = self.transform_selection(frame, None)?;
        if !selection.capabilities.translate {
            return Err(refused("the selection cannot be moved"));
        }
        let motion = Motion {
            picture: Affine::translation(delta),
            local_scale: None,
            turned: 0.,
            guides: [None; 2],
        };
        let changes = selection
            .edits(&motion, HandleKind::Move)
            .ok_or_else(|| refused("the selection cannot be moved"))?;
        let transition =
            self.commit_transform(&selection, &changes, frame, self.selection_bookmark())?;
        Ok(self.result(transition))
    }

    fn commit_transform(
        &mut self,
        selection: &TransformSelection,
        changes: &[Vec<Edit>],
        frame: u32,
        selection_before: Bookmark,
    ) -> Result<Option<(Frame, RevisionChange)>, EditorError> {
        let draft = Self::transformed(
            &self.working,
            selection
                .members
                .iter()
                .zip(changes.iter().map(Vec::as_slice)),
        )?;
        if draft == self.working {
            return Ok(None);
        }
        let before = Arc::clone(&self.working);
        let values = selection
            .history(changes)
            .expect("transform edits have undo values");
        let sites = values
            .transform_sites()
            .expect("only transform fields were written");
        let previous_frame = std::mem::replace(&mut self.frame, frame);
        let transition = self
            .install_artwork_edit(draft, &sites)
            .inspect_err(|_| self.frame = previous_frame)?;
        self.remember_values(before, selection_before, Some(values));
        Ok(Some(transition))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scale_stays_off_zero_on_the_side_it_came_from() {
        assert_eq!(thick(0.5, 1.), 0.5);
        assert_eq!(thick(0.0002, 1.), THINNEST);
        assert_eq!(thick(-0.0002, 1.), -THINNEST);
        assert_eq!(thick(0., -2.), -THINNEST);
    }
}
