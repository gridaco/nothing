//! The editable string and its draft layout live with the editor session.
mod buffer;

use super::{
    Bookmark, EditResult, EditorError, EditorFeedback, EditorSession, Frame, LayerRef, Target,
    geometry, transform::Affine,
};
use crate::{
    graphics::{Content, LabelText},
    project::{text_patch::TextPreview, transform_patch::LayerTarget},
    render::text::{EditLayout, ShapedLabel, TextAffinity, TextPosition},
};
use buffer::Buffer;
pub use buffer::TextAction;
use n4_format::model::{PropertyId, Stated, Value};
use serde::Serialize;
use skia_safe::Typeface;
use std::{
    path::PathBuf,
    sync::{Arc, mpsc},
};

type Point = [f64; 2];
type Segment = [Point; 2];
type Quad = [Point; 4];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextEditState {
    pub session: u64,
    pub sequence: u64,
    pub layer: LayerRef,
    pub text: String,
    pub selected_text: String,
    pub composing: bool,
    pub caret: Segment,
    pub selection: Vec<Quad>,
    pub preedit: Vec<Segment>,
    pub bounds: Quad,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub detached: bool,
}

struct Label {
    font: PathBuf,
    face: Typeface,
    size: u32,
    width: u32,
    matrix: Affine,
    inverse: Affine,
    targets: Arc<[LayerTarget]>,
}

impl Label {
    fn layout(&self, text: &str) -> anyhow::Result<(EditLayout, Arc<ShapedLabel>)> {
        let (layout, shape) =
            EditLayout::prepare(text, &self.font, self.face.clone(), self.size, self.width)?;
        Ok((layout, Arc::new(shape)))
    }
}

pub(super) struct TextEdit {
    session: u64,
    revision: u64,
    pub(super) frame: u32,
    layer: LayerRef,
    selection_before: Bookmark,
    original: String,
    buffer: Buffer,
    label: Label,
    layout: EditLayout,
    display: String,
    layout_current: bool,
    shape: Arc<ShapedLabel>,
    affinity: TextAffinity,
    sequence: u64,
    submitted: u64,
    picture: Option<(u64, Result<Frame, EditorError>)>,
    error: Option<String>,
    detached: bool,
}

impl TextEdit {
    pub(super) fn state(&self) -> TextEditState {
        let (anchor, focus) = self.buffer.selection();
        let range = anchor.min(focus)..anchor.max(focus);
        let preedit_range = self.buffer.preedit_range();
        let selection = if self.layout_current && preedit_range.is_none() {
            self.layout
                .selection(range.clone())
                .into_iter()
                .map(|rect| self.quad(rect))
                .collect()
        } else {
            Vec::new()
        };
        let preedit = preedit_range
            .filter(|_| self.layout_current)
            .map(|range| self.layout.selection(range))
            .unwrap_or_default()
            .into_iter()
            .map(|[l, _, r, b]| [[l, b], [r, b]].map(|point| self.label.matrix.apply(point)))
            .collect();
        let [width, height] = self.layout.bounds();
        TextEditState {
            session: self.session,
            sequence: self.sequence,
            layer: self.layer.clone(),
            text: self.buffer.text().into(),
            selected_text: self.buffer.text()[range].into(),
            composing: self.buffer.composing(),
            caret: self
                .layout
                .caret(self.position())
                .map(|point| self.label.matrix.apply(point)),
            selection,
            preedit,
            bounds: self.quad([0., 0., width, height]),
            error: self.error.clone(),
            detached: self.detached,
        }
    }

    fn position(&self) -> TextPosition {
        TextPosition {
            offset: self.buffer.display_focus().min(self.display.len()),
            affinity: self.affinity,
        }
    }

    fn quad(&self, [l, t, r, b]: [f64; 4]) -> Quad {
        [[l, t], [r, t], [r, b], [l, b]].map(|point| self.label.matrix.apply(point))
    }

    fn move_to(&mut self, position: TextPosition, extend: bool) -> bool {
        if self.buffer.composing() || !self.layout_current {
            return false;
        }
        let anchor = if extend {
            self.buffer.selection().0
        } else {
            position.offset
        };
        let changed =
            self.buffer.select(anchor, position.offset) || self.affinity != position.affinity;
        self.affinity = position.affinity;
        changed
    }

    fn input(&mut self, action: TextAction) -> bool {
        let position = self.position();
        match action {
            TextAction::Up { extend } => {
                self.move_to(self.layout.vertical(position, false), extend)
            }
            TextAction::Down { extend } => {
                self.move_to(self.layout.vertical(position, true), extend)
            }
            TextAction::LineStart { extend } => {
                self.move_to(self.layout.line_edge(position, false), extend)
            }
            TextAction::LineEnd { extend } => {
                self.move_to(self.layout.line_edge(position, true), extend)
            }
            _ => {
                let prior = self.buffer.display();
                let changed = self.buffer.apply(action);
                if changed {
                    self.affinity = TextAffinity::Downstream;
                    let next = self.buffer.display();
                    if prior != next {
                        match self.label.layout(&next) {
                            Ok((layout, shape)) => {
                                self.layout = layout;
                                self.display = next;
                                self.layout_current = true;
                                self.shape = shape;
                                if !self.detached {
                                    self.error = None;
                                }
                                self.sequence += 1;
                            }
                            Err(error) => {
                                self.layout_current = false;
                                self.error = Some(format!("{error:#}"));
                            }
                        }
                    }
                }
                changed
            }
        }
    }
}

pub(super) struct PreviewWork {
    session: u64,
    revision: u64,
    sequence: u64,
    picture: mpsc::Receiver<anyhow::Result<Frame>>,
}

fn not_editable(message: impl Into<String>) -> EditorError {
    EditorError::new("notEditable", message)
}

impl EditorSession {
    fn text_label(&self, frame: u32, layer: &LayerRef) -> Result<(String, Label), EditorError> {
        let (file, node) = self
            .authored_layer(layer)
            .map_err(|error| not_editable(error.message))?;
        let copy = match node.stated(PropertyId::Copy) {
            Some(Stated::Written(Value::Text(copy))) => copy.clone(),
            Some(Stated::Held(reason)) => return Err(not_editable(reason)),
            _ => return Err(not_editable("select an editable plain text layer")),
        };
        Ok((copy, self.text_edit_label(frame, layer, &file)?))
    }

    pub(super) fn can_edit_copy_on_canvas(
        &self,
        frame: u32,
        layer: &LayerRef,
        file: &std::path::Path,
    ) -> bool {
        self.text_edit_label(frame, layer, file).is_ok()
    }

    fn text_edit_label(
        &self,
        frame: u32,
        layer: &LayerRef,
        file: &std::path::Path,
    ) -> Result<Label, EditorError> {
        let graphic = geometry::layer_source(self.project(), self.inspection(), layer)
            .ok_or_else(|| not_editable("text layer is unavailable"))?;
        let Content::Label {
            font, size, width, ..
        } = &graphic.content
        else {
            return Err(not_editable("text layer is unavailable"));
        };
        let face = self
            .viewer
            .snapshot
            .text_layouts
            .face(font)
            .ok_or_else(|| not_editable("text face is unavailable"))?;
        let matrix = self
            .geometry(frame, layer)?
            .local_to_composition
            .map(Affine::from_rows)
            .ok_or_else(|| not_editable("text is outside its active frames"))?;
        let inverse = matrix
            .inverse()
            .ok_or_else(|| not_editable("text transform is singular"))?;
        let mut targets = Vec::new();
        self.viewer
            .snapshot
            .document
            .visit_artwork_uses(Some(frame), |path, owner| {
                if path == file {
                    targets.push(LayerTarget {
                        owner,
                        address: layer.layers.clone(),
                    });
                }
            });
        targets.sort_unstable();
        targets.dedup();
        if targets.is_empty() {
            return Err(not_editable("text layer has no visible artwork use"));
        }
        Ok(Label {
            font: font.clone(),
            face,
            size: *size,
            width: *width,
            matrix,
            inverse,
            targets: targets.into(),
        })
    }

    pub(super) fn begin_text_edit(
        &mut self,
        frame: u32,
        layer: Option<LayerRef>,
    ) -> Result<EditResult, EditorError> {
        self.no_placement_move()?;
        self.frame_in_project(frame)?;
        if frame != self.frame {
            return Err(not_editable("park the playhead on the text edit frame"));
        }
        let layer = layer
            .or_else(|| match self.selections.as_slice() {
                [Target::Layer { layer }] => Some(layer.clone()),
                _ => None,
            })
            .ok_or_else(|| not_editable("select one plain text layer"))?;
        if geometry::layer_source(self.project(), self.inspection(), &layer).is_some_and(
            |graphic| {
                matches!(
                    &graphic.content,
                    Content::Label {
                        text: LabelText::Spans(_),
                        ..
                    }
                )
            },
        ) {
            // TODO(editor): Preserve spans and their bindings when editing copy on the canvas.
            let mut result = self.result(None);
            result.feedback = Some(EditorFeedback::Rejection {
                code: "unsupportedCanvasText",
                message: "Text with named spans can’t be edited on the canvas yet.".into(),
            });
            return Ok(result);
        }
        let (original, label) = self.text_label(frame, &layer)?;
        let (layout, shape) = label.layout(&original).map_err(EditorError::operation)?;
        self.scrub = None;
        self.reset_viewport_input();
        let selection_before = self.selection_bookmark();
        self.change_selection(vec![Target::Layer {
            layer: layer.clone(),
        }]);
        self.change_hover(None);
        self.set_handle(None);
        self.hud_version += 1;
        let mut buffer = Buffer::new(original.clone());
        buffer.apply(TextAction::SelectAll);
        self.text_edit = Some(TextEdit {
            session: self.hud_version,
            revision: self.viewer.snapshot.revision,
            frame,
            layer,
            selection_before,
            buffer,
            display: original.clone(),
            original,
            label,
            layout,
            layout_current: true,
            shape,
            affinity: TextAffinity::Downstream,
            sequence: 1,
            submitted: 0,
            picture: None,
            error: None,
            detached: false,
        });
        self.poll_text_preview();
        Ok(self.result(None))
    }

    fn held_text_edit(&mut self, session: u64) -> Result<&mut TextEdit, EditorError> {
        self.text_edit
            .as_mut()
            .filter(|edit| edit.session == session)
            .ok_or_else(|| EditorError::new("noTextEdit", "the text edit session ended"))
    }

    pub(super) fn text_edit_input(
        &mut self,
        session: u64,
        action: TextAction,
    ) -> Result<EditResult, EditorError> {
        if self.held_text_edit(session)?.input(action) {
            self.hud_version += 1;
            self.poll_text_preview();
        }
        Ok(self.result(None))
    }

    pub(super) fn text_edit_point(
        &mut self,
        session: u64,
        point: Point,
        sequence: Option<u64>,
        click_count: Option<u8>,
        extend: bool,
    ) -> Result<EditResult, EditorError> {
        if !point.into_iter().all(f64::is_finite) {
            return Err(EditorError::new(
                "invalidPoint",
                "text position must be finite",
            ));
        }
        let count = click_count.unwrap_or(1);
        if !(1..=4).contains(&count) {
            return Err(EditorError::new(
                "invalidRequest",
                "text click count must be from one to four",
            ));
        }
        let edit = self.held_text_edit(session)?;
        if sequence.is_some_and(|sequence| sequence != edit.sequence) {
            return Ok(self.result(None));
        }
        if edit.buffer.composing() || !edit.layout_current || edit.detached {
            return Ok(self.result(None));
        }
        let local = edit.label.inverse.apply(point);
        let changed = if extend || count == 1 {
            edit.move_to(edit.layout.position_at(local), extend)
        } else {
            let range = match count {
                2 => edit.layout.word_at(local),
                3 => edit.layout.line_at(local),
                _ => 0..edit.buffer.text().len(),
            };
            let changed = edit.buffer.select(range.start, range.end)
                || edit.affinity != TextAffinity::Upstream;
            edit.affinity = TextAffinity::Upstream;
            changed
        };
        if changed {
            self.hud_version += 1;
        }
        Ok(self.result(None))
    }

    pub(super) fn finish_text_edit(
        &mut self,
        session: u64,
        commit: bool,
    ) -> Result<EditResult, EditorError> {
        let edit = self.held_text_edit(session)?;
        if commit && edit.buffer.composing() {
            return Err(EditorError::new(
                "gestureActive",
                "finish or cancel IME composition first",
            ));
        }
        if commit && edit.detached {
            return Err(EditorError::new(
                "outsideChange",
                "the source text changed outside. Copy the draft before closing it",
            ));
        }
        let changed = commit && edit.buffer.text() != edit.original;
        let selection_before = edit.selection_before.clone();
        let mut result = if changed {
            let (layer, frame, value) = (
                edit.layer.clone(),
                edit.frame,
                serde_json::json!(edit.buffer.text()),
            );
            self.set_property(layer, "copy", &value, false, frame, Some(selection_before))?
        } else {
            if commit {
                self.remember_selection(selection_before);
            } else {
                self.restore_selection(&selection_before);
            }
            self.result(None)
        };
        self.text_edit = None;
        self.hud_version += 1;
        self.point_handle();
        result.state = self.state();
        Ok(result)
    }

    /// Rebind only if the accepted reload retained this target and the input
    /// string still agrees. Keep incompatible drafts available for copying.
    pub(super) fn rebind_text_edit(&mut self) {
        let Some(mut edit) = self.text_edit.take() else {
            return;
        };
        edit.selection_before.rebind(self);
        let target = Target::Layer {
            layer: edit.layer.clone(),
        };
        let compatible =
            !edit.detached && edit.frame == self.frame && self.selections.contains(&target);
        let label = compatible
            .then(|| self.text_label(edit.frame, &edit.layer).ok())
            .flatten()
            .filter(|(copy, _)| *copy == edit.original);
        if let Some((_, label)) = label
            && let Ok((layout, shape)) = label.layout(&edit.buffer.display())
        {
            edit.label = label;
            edit.layout = layout;
            edit.display = edit.buffer.display();
            edit.layout_current = true;
            edit.error = None;
            edit.shape = shape;
            edit.revision = self.viewer.snapshot.revision;
            edit.sequence += 1;
            edit.picture = None;
        } else {
            edit.detached = true;
            edit.error = Some("Text changed outside. Copy the draft before closing it.".into());
            edit.picture = None;
        }
        self.text_edit = Some(edit);
        self.poll_text_preview();
    }

    pub fn editor_preview_active(&self, revision: u64, frame: u32, gesture: u64) -> bool {
        self.text_preview_active(revision, frame, gesture)
            || self.transform_preview_active(revision, frame, gesture)
    }

    pub(super) fn editor_preview_sequence(&self, gesture: u64) -> Option<u64> {
        self.text_edit
            .as_ref()
            .filter(|edit| edit.session == gesture)
            .map(|edit| edit.sequence)
            .or_else(|| self.transform.as_ref().map(|held| held.state().sequence))
    }

    pub fn take_editor_preview(
        &mut self,
        revision: u64,
        frame: u32,
        gesture: u64,
        after: u64,
    ) -> Option<Result<(u64, Frame), EditorError>> {
        if self.text_preview_active(revision, frame, gesture) {
            self.take_text_preview(revision, frame, gesture, after)
        } else {
            self.take_transform_preview(revision, frame, gesture, after)
        }
    }

    pub(super) fn text_preview_active(&self, revision: u64, frame: u32, session: u64) -> bool {
        self.text_edit.as_ref().is_some_and(|edit| {
            !edit.detached
                && edit.revision == revision
                && edit.frame == frame
                && edit.session == session
        })
    }

    pub(super) fn take_text_preview(
        &mut self,
        revision: u64,
        frame: u32,
        session: u64,
        after: u64,
    ) -> Option<Result<(u64, Frame), EditorError>> {
        self.poll_text_preview();
        if !self.text_preview_active(revision, frame, session) {
            return None;
        }
        let edit = self.text_edit.as_ref()?;
        let (sequence, picture) = edit.picture.as_ref()?;
        (*sequence > after && (picture.is_ok() || *sequence == edit.sequence))
            .then(|| picture.clone().map(|picture| (*sequence, picture)))
    }

    pub(super) fn poll_text_preview(&mut self) {
        if let Some(work) = &self.text_preview_work {
            let picture = match work.picture.try_recv() {
                Ok(result) => result.map_err(EditorError::operation),
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => Err(EditorError::new(
                    "operationFailed",
                    "text preview worker stopped",
                )),
            };
            if let Some(edit) = &mut self.text_edit
                && edit.session == work.session
                && edit.revision == work.revision
                && !edit.detached
            {
                edit.picture = Some((work.sequence, picture));
            }
            self.text_preview_work = None;
        }
        if self.text_edit.is_some() && self.preview_work.is_some() {
            self.poll_transform_preview();
            if self.preview_work.is_some() {
                return;
            }
        }
        let Some(edit) = &mut self.text_edit else {
            return;
        };
        if edit.detached || edit.submitted == edit.sequence {
            return;
        }
        let draft = TextPreview {
            targets: Arc::clone(&edit.label.targets),
            text: edit.display.clone(),
            shape: Arc::clone(&edit.shape),
        };
        edit.submitted = edit.sequence;
        match self.viewer.request_artwork_preview(draft, edit.frame) {
            Ok(picture) => {
                self.text_preview_work = Some(PreviewWork {
                    session: edit.session,
                    revision: edit.revision,
                    sequence: edit.sequence,
                    picture,
                });
            }
            Err(error) => edit.picture = Some((edit.sequence, Err(EditorError::operation(error)))),
        }
    }
}
