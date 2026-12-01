//! Text edit wire types. The buffer retains native IME and caret behavior tests.
mod buffer;

use super::{EditResult, EditorError, EditorSession, Frame, LayerRef};
pub use buffer::TextAction;
use serde::Serialize;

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

impl EditorSession {
    pub(super) fn begin_text_edit(
        &mut self,
        frame: u32,
        _layer: Option<LayerRef>,
    ) -> Result<EditResult, EditorError> {
        self.no_placement_move()?;
        self.frame_in_project(frame)?;
        Err(EditorError::new(
            "notEditable",
            "edit NCF text copy in the source",
        ))
    }

    #[doc(hidden)]
    pub fn editor_preview_active(&self, _revision: u64, _frame: u32, _gesture: u64) -> bool {
        false
    }

    #[doc(hidden)]
    pub fn take_editor_preview(
        &mut self,
        _revision: u64,
        _frame: u32,
        _gesture: u64,
        _after: u64,
    ) -> Option<Result<(u64, Frame), EditorError>> {
        None
    }
}
