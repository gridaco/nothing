//! Viewport transform wire types and gesture admission.
use super::{EditorError, EditorSession, EditorState};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use super::LayerRef;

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

impl EditorSession {
    pub(super) fn begin_transform(
        &mut self,
        frame: u32,
        point: [f64; 2],
        pixel: Option<f64>,
    ) -> Result<EditorState, EditorError> {
        self.no_placement_move()?;
        self.frame_in_project(frame)?;
        self.reset_viewport_input();
        let selection_before = self.selection_bookmark();
        self.select_at(frame, point, pixel).ok();
        self.remember_selection(selection_before);
        Ok(self.state())
    }
}
