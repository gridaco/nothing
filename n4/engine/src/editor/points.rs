//! Resolved picture-space controls shared by the HUD and hosts.
use super::EditorSession;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PointTool {
    Pivot,
    GeometryAnchor,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PointControl {
    pub point: [f64; 2],
    pub editable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<[f64; 2]>,
}

impl PointControl {
    pub(super) fn new(point: [f64; 2], reason: Option<&'static str>) -> Self {
        Self {
            point,
            editable: reason.is_none(),
            reason,
            anchor: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PointControls {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pivot: Option<PointControl>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub geometry_anchor: Option<PointControl>,
}

impl EditorSession {
    pub(super) fn point_tool_at(&self, controls: Option<PointControls>) -> Option<PointTool> {
        match self.point_tool? {
            PointTool::Pivot => controls?
                .pivot
                .filter(|point| point.editable)
                .map(|_| PointTool::Pivot),
            PointTool::GeometryAnchor => {
                controls?.geometry_anchor.map(|_| PointTool::GeometryAnchor)
            }
        }
    }
}
