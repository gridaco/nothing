//! Hold an NCF literal copy draft and the layout of its private picture.
mod buffer;

use super::{
    Bookmark, EditResult, EditorError, EditorFeedback, EditorSession, LayerRef, Target, geometry,
    ncf::{NcfDocuments, child_address, copy_refusal, geometry_of, top_drawable_index},
    preview::ArtworkPreview,
    transform::Affine,
};
use crate::{
    host::Viewer,
    render::ncf::{ArtworkPatch, EditorText, NcfEditLayout, Scene, TextAffinity, TextPosition},
};
use buffer::Buffer;
pub use buffer::TextAction;
use nothing_format::ncf::{ExactTime, node_at};
use serde::Serialize;
use std::sync::Arc;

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
    scene: Arc<Scene>,
    layer: Vec<usize>,
    owner: Vec<usize>,
    owner_byte: usize,
    top_drawable: usize,
    time: ExactTime,
    viewport: [u32; 2],
    standalone: bool,
}

impl Label {
    fn layout(&self, replacement: Option<&str>) -> Result<EditorText, EditorError> {
        self.scene
            .editor_text(
                self.viewport,
                &self.time,
                &self.layer,
                self.standalone,
                replacement,
            )
            .map_err(EditorError::operation)?
            .ok_or_else(|| not_editable("the text has no editable layout at this frame"))
    }

    fn patch(&self, copy: String) -> Arc<ArtworkPatch> {
        let mut patch = ArtworkPatch::default();
        patch.add_copy(
            self.scene.document().path(),
            self.owner_byte,
            self.top_drawable,
            copy,
        );
        Arc::new(patch)
    }
}

pub(super) struct TextEdit {
    session: u64,
    frame: u32,
    layer: LayerRef,
    before: Bookmark,
    original: String,
    buffer: Buffer,
    label: Label,
    layout: NcfEditLayout,
    matrix: Affine,
    display: String,
    layout_current: bool,
    affinity: TextAffinity,
    sequence: u64,
    patch: Arc<ArtworkPatch>,
    preview: ArtworkPreview,
    error: Option<String>,
    detached: bool,
}

impl TextEdit {
    fn quad(&self, [l, t, r, b]: [f64; 4]) -> Quad {
        [[l, t], [r, t], [r, b], [l, b]].map(|point| self.matrix.apply(point))
    }

    fn position(&self) -> TextPosition {
        TextPosition {
            offset: self.buffer.display_focus().min(self.display.len()),
            affinity: self.affinity,
        }
    }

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
            .map(|[l, _, r, b]| [[l, b], [r, b]].map(|point| self.matrix.apply(point)))
            .collect();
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
                .map(|point| self.matrix.apply(point)),
            selection,
            preedit,
            bounds: self.quad(self.layout.bounds()),
            error: self.error.clone(),
            detached: self.detached,
        }
    }

    pub(super) fn preview_sequence(&self, frame: u32, gesture: u64) -> Option<u64> {
        (!self.detached && frame == self.frame && gesture == self.session).then_some(self.sequence)
    }

    pub(super) fn poll_preview(&mut self, viewer: &Viewer) {
        if !self.detached {
            self.preview
                .poll(viewer, self.frame, self.sequence, &self.patch);
        }
    }

    pub(super) fn preview(&mut self) -> &mut ArtworkPreview {
        &mut self.preview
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

    fn update_layout(&mut self, next: String, sampled: EditorText) {
        self.patch = if next == self.original {
            Arc::default()
        } else {
            self.label.patch(next.clone())
        };
        self.layout = sampled.layout;
        self.matrix = geometry::affine(&sampled.matrix);
        self.display = next;
        self.layout_current = true;
        self.error = None;
        self.sequence += 1;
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
                if !self.buffer.apply(action) {
                    return false;
                }
                self.affinity = TextAffinity::Downstream;
                if self.detached {
                    return true;
                }
                let next = self.buffer.display();
                if next == self.display {
                    self.layout_current = true;
                    self.error = None;
                } else {
                    match self.label.layout(Some(&next)) {
                        Ok(sampled) => self.update_layout(next, sampled),
                        Err(error) => {
                            self.layout_current = false;
                            self.error = Some(error.message);
                        }
                    }
                }
                true
            }
        }
    }
}

fn not_editable(message: impl Into<String>) -> EditorError {
    EditorError::new("notEditable", message)
}

impl EditorSession {
    pub(super) fn no_text_edit(&self) -> Result<(), EditorError> {
        if self.text_edit.is_some() {
            return Err(EditorError::new(
                "gestureActive",
                "finish or cancel the text edit first",
            ));
        }
        Ok(())
    }

    fn text_label(&self, frame: u32, layer: &LayerRef) -> Result<Label, EditorError> {
        let sample = geometry::ncf_sample(self.project(), self.inspection(), frame, layer)
            .ok_or_else(|| not_editable("the text is outside this placement's active frames"))?;
        let xml = sample.scene.document().xml();
        let shape = node_at(&xml, &layer.layers).map_err(EditorError::operation)?;
        let text = geometry_of(shape)
            .filter(|node| shape.has_tag_name("shape") && node.has_tag_name("text"))
            .ok_or_else(|| not_editable("select a plain text layer"))?;
        if let Some(reason) = copy_refusal(text) {
            return Err(EditorError::new("unsupportedCanvasText", reason));
        }
        Ok(Label {
            scene: Arc::clone(sample.scene),
            layer: layer.layers.clone(),
            owner: child_address(&layer.layers, text),
            owner_byte: text.range().start,
            top_drawable: top_drawable_index(xml.root_element(), layer.layers[0]),
            time: sample.time,
            viewport: self.project().size,
            standalone: sample.standalone,
        })
    }

    pub(super) fn begin_text_edit(
        &mut self,
        frame: u32,
        layer: Option<LayerRef>,
    ) -> Result<EditResult, EditorError> {
        self.no_placement_move()?;
        self.no_text_edit()?;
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
        let label = match self.text_label(frame, &layer) {
            Ok(label) => label,
            Err(error) if error.code == "unsupportedCanvasText" => {
                let mut result = self.result(None);
                result.feedback = Some(EditorFeedback::Rejection {
                    code: error.code,
                    message: error.message,
                });
                return Ok(result);
            }
            Err(error) => return Err(error),
        };
        let sampled = label.layout(None)?;
        let matrix = geometry::affine(&sampled.matrix);
        if matrix.inverse().is_none() {
            return Err(not_editable("the text transform is flat"));
        }
        if self.property_run.take().is_some() {
            self.settle();
        }
        self.reset_viewport_input();
        let before = self.selection_bookmark();
        self.change_selection(vec![Target::Layer {
            layer: layer.clone(),
        }]);
        self.change_hover(None);
        self.set_handle(None);
        self.hud_version += 1;
        let mut buffer = Buffer::new(sampled.text.clone());
        buffer.apply(TextAction::SelectAll);
        let mut edit = TextEdit {
            session: self.hud_version,
            frame,
            layer,
            before,
            buffer,
            original: sampled.text.clone(),
            display: sampled.text,
            label,
            layout: sampled.layout,
            matrix,
            layout_current: true,
            affinity: TextAffinity::Downstream,
            sequence: 1,
            patch: Arc::default(),
            preview: ArtworkPreview::default(),
            error: None,
            detached: false,
        };
        edit.poll_preview(&self.viewer);
        self.text_edit = Some(edit);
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
            if let Some(edit) = &mut self.text_edit {
                edit.poll_preview(&self.viewer);
            }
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
        if sequence.is_some_and(|sequence| sequence != edit.sequence)
            || edit.buffer.composing()
            || !edit.layout_current
            || edit.detached
        {
            return Ok(self.result(None));
        }
        let local = edit
            .matrix
            .inverse()
            .ok_or_else(|| not_editable("the text transform is flat"))?
            .apply(point);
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
        let held = self.held_text_edit(session)?;
        if commit && held.buffer.composing() {
            return Err(EditorError::new(
                "gestureActive",
                "finish or cancel IME composition first",
            ));
        }
        if commit && held.detached {
            return Err(EditorError::new(
                "outsideChange",
                "the source text changed outside. Copy the draft before closing it",
            ));
        }
        let mut held = self.text_edit.take().expect("checked text edit");
        let result = if commit && held.original != held.buffer.text() {
            held.label
                .scene
                .document()
                .edit_copy(&held.label.owner, held.buffer.text())
                .map_err(EditorError::operation)
                .and_then(|doc| {
                    self.commit_ncf_documents(
                        &NcfDocuments::from([(doc.path().to_owned(), doc)]),
                        held.before.clone(),
                    )
                })
        } else {
            if commit {
                self.remember_selection(held.before.clone());
            } else {
                self.restore_selection(&held.before);
            }
            Ok(self.result(None))
        };
        self.hud_version += 1;
        match result {
            Ok(mut result) => {
                result.state = self.state();
                Ok(result)
            }
            Err(error) => {
                held.error = Some(error.message.clone());
                self.text_edit = Some(held);
                Err(error)
            }
        }
    }

    /// An ordinal can be reused only when the accepted source still has the
    /// same bytes. Preserve incompatible drafts for copying out of the editor.
    pub(super) fn rebind_text_edit(&mut self) {
        let Some(mut edit) = self.text_edit.take() else {
            return;
        };
        edit.before.rebind(self);
        let compatible = (!edit.detached && edit.frame == self.frame)
            .then(|| self.text_label(edit.frame, &edit.layer).ok())
            .flatten()
            .filter(|label| {
                let before = edit.label.scene.document();
                let after = label.scene.document();
                before.path() == after.path() && before.source() == after.source()
            });
        let next = edit.buffer.display();
        if let Some(label) = compatible
            && let Ok(sampled) = label.layout(Some(&next))
            && geometry::affine(&sampled.matrix).inverse().is_some()
        {
            edit.label = label;
            edit.update_layout(next, sampled);
            self.change_selection(vec![Target::Layer {
                layer: edit.layer.clone(),
            }]);
        } else {
            edit.detached = true;
            edit.error = Some(
                "The original text is no longer editable here. Copy the draft before closing it."
                    .into(),
            );
        }
        edit.preview = ArtworkPreview::default();
        edit.poll_preview(&self.viewer);
        self.text_edit = Some(edit);
        self.hud_version += 1;
    }
}
