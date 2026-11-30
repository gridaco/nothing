//! Moving, turning and scaling a layer by its handles in the picture.
//!
//! A gesture is a change to the matrix a layer is drawn through. What it writes
//! is the layer's five values in its artwork file, and only the ones that moved.
//! A value that is keyed takes the change as a key at the playhead.
use super::{
    Draft, EditResult, EditorError, EditorSession, EditorState, LayerRef, Target,
    properties::{ValueEdits, edit_at},
    transform::{Affine, Values},
};
use crate::{
    model::{Edit, Node, PropertyId, Value},
    project::{Drafts, artwork},
};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Arc};

/// How near the pointer has to come, in screen pixels.
const CORNER: f64 = 7.;
const EDGE: f64 = 4.;
/// Outside a corner, a pointer this near turns the layer.
const TURN: f64 = 22.;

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
    pub layer: LayerRef,
    pub kind: HandleKind,
    pub edge: [i8; 2],
    /// Layer pixels to picture pixels when the gesture began: two affine rows.
    pub matrix: [[f64; 3]; 2],
    /// The pointer when the gesture began, in picture pixels.
    pub from: [f64; 2],
    /// The point a turn goes about, in picture pixels.
    pub center: [f64; 2],
    /// For a scale, the point that stays and the point held, in layer pixels.
    pub anchor: [f64; 2],
    pub held: [f64; 2],
}

pub(super) struct TransformGesture {
    /// The working text when the gesture began. Every step starts from it.
    origin: Draft,
    subject: Subject,
    /// The playhead when the gesture began.
    frame: u32,
    /// The angle of the last step, so a turn past half way keeps going.
    turned: f64,
    /// The edits of the last step, which make the gesture so far.
    latest: Vec<Edit>,
    pub(super) state: TransformState,
}

impl TransformGesture {
    /// What the gesture has done so far, as edits that can be made again.
    pub(super) fn pending(self) -> Option<ValueEdits> {
        let Subject {
            file, layer, node, ..
        } = self.subject;
        (!self.latest.is_empty())
            .then(|| ValueEdits::of(file, &layer, &node, self.latest))
            .flatten()
    }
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
    /// Layer pixels to picture pixels.
    world: Affine,
    /// The parent's pixels to picture pixels.
    parent: Affine,
    /// Left, top, right, bottom in layer pixels.
    bounds: [f64; 4],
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
    fn corners(&self) -> [[f64; 2]; 4] {
        let [left, top, right, bottom] = self.bounds;
        [[left, top], [right, top], [right, bottom], [left, bottom]]
    }

    /// The corner or the middle of a side that `edge` names, in layer pixels.
    fn point(&self, edge: [i8; 2]) -> [f64; 2] {
        let [left, top, right, bottom] = self.bounds;
        let along = |side: i8, low: f64, high: f64| match side {
            -1 => low,
            1 => high,
            _ => (low + high) / 2.,
        };
        [along(edge[0], left, right), along(edge[1], top, bottom)]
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

impl EditorSession {
    /// The selected layer, when it is the one thing selected.
    fn single_layer(&self) -> Option<&LayerRef> {
        match self.selections.as_slice() {
            [Target::Layer { layer }] => Some(layer),
            _ => None,
        }
    }

    fn subject(&self, frame: u32, layer: &LayerRef) -> Result<Subject, EditorError> {
        let (file, node) = self
            .authored_layer(layer)
            .map_err(|error| refused(error.message))?;
        let geometry = self.geometry(frame, layer)?;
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
        Ok(Subject {
            layer: layer.clone(),
            file,
            node,
            local,
            values,
            world,
            parent,
            bounds,
        })
    }

    /// The corners of the box that takes handles, in picture pixels: a single
    /// selected layer whose place can be edited at this frame.
    pub(super) fn handle_corners(&self, frame: u32) -> Option<[[f64; 2]; 4]> {
        let subject = self.subject(frame, self.single_layer()?).ok()?;
        Some(subject.corners().map(|corner| subject.world.apply(corner)))
    }

    /// What the pointer would hold of the selection. `pixel` is the size of
    /// one screen pixel in picture pixels.
    pub(super) fn handle_at(
        &self,
        frame: u32,
        point: [f64; 2],
        pixel: Option<f64>,
    ) -> Option<Handle> {
        let subject = self.subject(frame, self.single_layer()?).ok()?;
        let pixel = pixel.filter(|size| size.is_finite() && *size > 0.);
        Self::handle_of(&subject, point, pixel.unwrap_or(1.))
    }

    fn handle_of(subject: &Subject, point: [f64; 2], pixel: f64) -> Option<Handle> {
        let [left, top, right, bottom] = subject.bounds;
        // An axis the box has no extent on cannot be scaled.
        let wide = right > left;
        let tall = bottom > top;
        let distance = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
        // Each of the layer's axes as it points on screen, at one length, so a
        // corner of a long flat box is still pulled along its diagonal.
        let Affine { a, b, c, d, .. } = subject.world;
        let unit = |x: f64, y: f64| {
            let length = x.hypot(y);
            if length > 0. {
                [x / length, y / length]
            } else {
                [0.; 2]
            }
        };
        let (across, down) = (unit(a, b), unit(c, d));
        let handle = |kind, edge: [i8; 2]| {
            let [ex, ey] = edge.map(f64::from);
            let x = ex * across[0] + ey * down[0];
            let y = ex * across[1] + ey * down[1];
            Handle {
                kind,
                edge,
                angle: y.atan2(x).to_degrees() + 0.,
            }
        };
        let corners: [[i8; 2]; 4] = [[-1, -1], [1, -1], [1, 1], [-1, 1]];
        let at = |edge| subject.world.apply(subject.point(edge));
        if wide && tall {
            let nearest = corners
                .into_iter()
                .map(|edge| (distance(at(edge), point), edge))
                .min_by(|a, b| a.0.total_cmp(&b.0))?;
            if nearest.0 <= CORNER * pixel {
                return Some(handle(HandleKind::Scale, nearest.1));
            }
        }
        let sides: [([i8; 2], [i8; 2], [i8; 2], bool); 4] = [
            ([0, -1], [-1, -1], [1, -1], tall),
            ([1, 0], [1, -1], [1, 1], wide),
            ([0, 1], [1, 1], [-1, 1], tall),
            ([-1, 0], [-1, 1], [-1, -1], wide),
        ];
        for (edge, from, to, scales) in sides {
            let (a, b) = (at(from), at(to));
            let along = [b[0] - a[0], b[1] - a[1]];
            let length = along[0].hypot(along[1]);
            if !scales || length == 0. {
                continue;
            }
            let t =
                ((point[0] - a[0]) * along[0] + (point[1] - a[1]) * along[1]) / (length * length);
            let nearest = [
                a[0] + along[0] * t.clamp(0., 1.),
                a[1] + along[1] * t.clamp(0., 1.),
            ];
            if (0. ..=1.).contains(&t) && distance(nearest, point) <= EDGE * pixel {
                return Some(handle(HandleKind::Scale, edge));
            }
        }
        let local = subject.world.inverse()?.apply(point);
        if (left..=right).contains(&local[0]) && (top..=bottom).contains(&local[1]) {
            return Some(handle(HandleKind::Move, [0, 0]));
        }
        corners
            .into_iter()
            .map(|edge| (distance(at(edge), point), edge))
            .filter(|(far, _)| *far <= TURN * pixel)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, edge)| handle(HandleKind::Rotate, edge))
    }

    pub(super) fn no_transform(&self) -> Result<(), EditorError> {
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
        self.frame_in_project(frame)?;
        self.pointer = Some((frame, point, pixel));
        let held = self.handle_at(frame, point, pixel).or_else(|| {
            // A hit that cannot be told is no reason to refuse the pointer.
            self.select_at(frame, point, pixel).ok()?;
            self.handle_at(frame, point, pixel)
                .filter(|handle| handle.kind == HandleKind::Move)
        });
        let Some(handle) = held else {
            self.point_handle();
            return Ok(self.state());
        };
        let layer = self.single_layer().expect("a handle has a layer").clone();
        let subject = self.subject(frame, &layer)?;
        if frame != self.frame {
            self.set_playhead(frame)?;
        }
        // The outline of what the pointer passed over would only be in the way.
        self.hover = None;
        let opposite = handle.edge.map(|side| -side);
        let state = TransformState {
            layer,
            kind: handle.kind,
            edge: handle.edge,
            matrix: [
                [subject.world.a, subject.world.c, subject.world.e],
                [subject.world.b, subject.world.d, subject.world.f],
            ],
            from: point,
            center: subject.world.apply(subject.values.pivot),
            anchor: subject.point(opposite),
            held: subject.point(handle.edge),
        };
        self.transform = Some(TransformGesture {
            origin: Arc::clone(&self.working),
            subject,
            frame: self.frame,
            turned: 0.,
            latest: Vec::new(),
            state,
        });
        self.hud_version += 1;
        Ok(self.state())
    }

    /// The values a gesture gives with the pointer at `point`. With `constrain`
    /// a move keeps to one axis, a turn stops on every fifteenth degree and a
    /// corner keeps the shape of the box.
    fn gesture_values(
        gesture: &TransformGesture,
        point: [f64; 2],
        constrain: bool,
    ) -> Option<(Values, f64)> {
        let TransformGesture { subject, state, .. } = gesture;
        let values = subject.values;
        let mut turned = gesture.turned;
        let next = match state.kind {
            HandleKind::Move => {
                let mut by = [point[0] - state.from[0], point[1] - state.from[1]];
                if constrain {
                    let axis = usize::from(by[0].abs() >= by[1].abs());
                    by[axis] = 0.;
                }
                values.edited(Affine::translation(by), subject.parent)?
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
                if constrain {
                    by = ((values.rotation + by) / 15.).round() * 15. - values.rotation;
                }
                values.edited(Affine::rotation(by, state.center), subject.parent)?
            }
            HandleKind::Scale => {
                let back = subject.world.inverse()?;
                let (now, began) = (back.apply(point), back.apply(state.from));
                let mut factors = [1.; 2];
                for axis in 0..2 {
                    let span = state.held[axis] - state.anchor[axis];
                    if state.edge[axis] != 0 && span != 0. {
                        // The pointer keeps the offset from the handle it began with.
                        let reach =
                            now[axis] - (began[axis] - state.held[axis]) - state.anchor[axis];
                        factors[axis] = reach / span;
                    }
                }
                if constrain && state.edge[0] != 0 && state.edge[1] != 0 {
                    let larger = if (factors[0] - 1.).abs() >= (factors[1] - 1.).abs() {
                        factors[0]
                    } else {
                        factors[1]
                    };
                    factors = [larger; 2];
                }
                for axis in 0..2 {
                    let scale = values.scale[axis];
                    factors[axis] = thick(scale * factors[axis], scale) / scale;
                }
                // Along the layer's own axes, so only its scale and place change.
                let local = values.matrix().after(Affine::scale(factors, state.anchor));
                values.read(local)
            }
        };
        let mut next = rounded(next);
        for axis in 0..2 {
            next.scale[axis] = thick(next.scale[axis], values.scale[axis]);
        }
        Some((next, turned))
    }

    /// The draft in which `subject` has the values `next`, and the edits that
    /// make it from `origin`.
    fn transformed(
        origin: &Draft,
        subject: &Subject,
        next: Values,
    ) -> Result<(Draft, Vec<Edit>), EditorError> {
        let changes = subject.changes(next);
        if changes.is_empty() {
            return Ok((Arc::clone(origin), changes));
        }
        let bytes = origin
            .get(&subject.file)
            .ok_or_else(|| refused("the artwork file is not part of the edit"))?;
        let text = artwork::apply(bytes, &changes).map_err(EditorError::operation)?;
        let mut files = Drafts::clone(origin);
        files.insert(subject.file.clone(), text.into());
        Ok((Arc::new(files), changes))
    }

    /// Every step is computed from the text the gesture began with, so
    /// returning the pointer to where it began restores that text exactly.
    pub(super) fn update_transform(
        &mut self,
        point: [f64; 2],
        constrain: bool,
    ) -> Result<EditResult, EditorError> {
        let Some(gesture) = &self.transform else {
            return Err(EditorError::new("noGesture", "no transform is active"));
        };
        if !point.iter().all(|v| v.is_finite()) {
            return Err(EditorError::new("invalidRequest", "point must be finite"));
        }
        let Some((next, turned)) = Self::gesture_values(gesture, point, constrain) else {
            return Err(refused("the layer is flat at this frame"));
        };
        let (draft, changes) = Self::transformed(&gesture.origin, &gesture.subject, next)?;
        if let Some(gesture) = &mut self.transform {
            gesture.turned = turned;
        }
        if let Some((_, at, _)) = &mut self.pointer {
            *at = point;
        }
        if draft == self.working {
            return Ok(self.result(None));
        }
        let transition = self.install_edit(draft)?;
        if let Some(gesture) = &mut self.transform {
            gesture.latest = changes;
        }
        Ok(self.result(Some(transition)))
    }

    pub(super) fn finish_transform(&mut self) -> Result<EditorState, EditorError> {
        let Some(gesture) = self.transform.take() else {
            return Err(EditorError::new("noGesture", "no transform is active"));
        };
        if gesture.origin != self.working {
            let origin = Arc::clone(&gesture.origin);
            self.remember(origin, gesture.pending());
        }
        self.hud_version += 1;
        self.point_handle();
        Ok(self.state())
    }

    pub(super) fn cancel_transform(&mut self) -> Result<EditResult, EditorError> {
        let Some(gesture) = self.transform.take() else {
            return Ok(self.result(None));
        };
        self.hud_version += 1;
        if gesture.origin == self.working {
            self.point_handle();
            return Ok(self.result(None));
        }
        let parked = std::mem::replace(&mut self.frame, gesture.frame);
        match self.install_edit(Arc::clone(&gesture.origin)) {
            Ok(transition) => Ok(self.result(Some(transition))),
            Err(error) => {
                // The draft stays open. Keep the way back to where the layer was.
                self.frame = parked;
                self.remember(gesture.origin, None);
                Err(error)
            }
        }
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
        let (draft, changes) = Self::transformed(&self.working, &subject, next)?;
        if draft == self.working {
            return Ok(self.result(None));
        }
        let previous = Arc::clone(&self.working);
        let transition = self.install_edit(draft)?;
        let Subject { file, node, .. } = subject;
        self.remember(previous, ValueEdits::of(file, layer, &node, changes));
        Ok(self.result(Some(transition)))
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
