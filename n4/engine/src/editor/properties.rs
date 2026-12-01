//! Reading and setting the values of a layer.
//!
//! A pane lists what the table says a layer has and what its file states of
//! each. A value is set by name. Neither side knows how the file spells it:
//! the editor asks the format for the layer and hands it an edit.
use super::{Draft, EditResult, EditorError, EditorSession, LayerRef, Target};
use crate::model::{EASINGS, LayerKind, ValueType};
use serde::Serialize;
use serde_json::Value as Json;
use std::sync::Arc;

/// One property of a layer: what it is, from the table, and what the layer's
/// file states of it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyState {
    pub name: &'static str,
    /// The part of a pane it is listed under.
    pub group: &'static str,
    #[serde(rename = "type")]
    pub kind: ValueType,
    /// `written` where the file states the value and `default` where it
    /// states none. `keyed` where it changes over time: the value is the one
    /// at the frame asked for, and setting it sets a key there. `held` where
    /// it cannot be read or set here, which has no value.
    pub state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Json>,
    /// The keys of a keyed value, in the order of their frames.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<KeyState>,
    /// The address to edit the sampled segment's easing, when representable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outgoing_key_frame: Option<i64>,
    /// Why a held value is held.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub default: Json,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<&'static str>,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub choices: &'static [&'static str],
    /// A text that may run over several lines.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub lines: bool,
    /// The viewport supplies an editing surface for this property at the sampled frame.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub canvas_editable: bool,
    pub keyable: bool,
}

/// One key as a host sees it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyState {
    /// The frame of the film at which this use of the layer shows the key.
    /// It may lie outside the film, where the use is cut short of it.
    pub frame: i64,
    pub value: Json,
    /// How the value leaves for the next key: a name from the list, or
    /// `{"cubic": [x1, y1, x2, y2]}`.
    pub easing: Json,
}

/// What `properties` answers.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyList {
    /// The frame of the film the values are read at.
    pub frame: u32,
    /// The easings a key may be given by name.
    pub easings: Vec<&'static str>,
    pub layers: Vec<LayerProperties>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerProperties {
    pub layer: LayerRef,
    pub kind: LayerKind,
    pub properties: Vec<PropertyState>,
}

fn refused(code: &'static str, message: impl Into<String>) -> EditorError {
    EditorError::new(code, message)
}

/// A run works on one scalar or copy value of an accepted layer. Its first
/// revision owns the undo snapshot, and later samples can restore it verbatim.
pub(super) struct PropertyRun {
    layer: LayerRef,
    name: String,
    frame: u32,
    revision: u64,
    began: Json,
    origin: Draft,
}

impl PropertyRun {
    fn has_value(&self, value: &Json) -> bool {
        match (self.began.as_f64(), value.as_f64()) {
            (Some(before), Some(after)) => before == after,
            _ => self.began == *value,
        }
    }
}

impl EditorSession {
    /// The properties of `layer`, or of each selected layer, with each value
    /// as it is at `frame`. A layer that is not written in an artwork file
    /// has none to list and is left out.
    pub(super) fn properties(
        &self,
        layer: Option<LayerRef>,
        frame: u32,
    ) -> Result<PropertyList, EditorError> {
        self.frame_in_project(frame)?;
        let listed = |layer: &LayerRef| {
            self.ncf_properties(layer, frame).unwrap_or_else(|| {
                Err(refused(
                    "notEditable",
                    "the occurrence does not place an NCF scene",
                ))
            })
        };
        let layers = match layer {
            Some(layer) => {
                if !self.valid_target(&Target::Layer {
                    layer: layer.clone(),
                }) {
                    return Err(refused("invalidTarget", "unknown target"));
                }
                vec![listed(&layer)?]
            }
            None => self
                .selections
                .iter()
                .filter_map(|target| match target {
                    Target::Layer { layer } => listed(layer).ok(),
                    _ => None,
                })
                .collect(),
        };
        Ok(PropertyList {
            frame,
            easings: EASINGS.iter().map(|(name, _)| *name).collect(),
            layers,
        })
    }

    pub(super) fn set_property(
        &mut self,
        layer: LayerRef,
        name: &str,
        wire: &Json,
        continues: bool,
        frame: u32,
    ) -> Result<EditResult, EditorError> {
        self.frame_in_project(frame)?;
        if !self.valid_target(&Target::Layer {
            layer: layer.clone(),
        }) {
            return Err(refused("invalidTarget", "unknown target"));
        }
        let patch = self.ncf_property_patch(&layer, name, wire, frame)?;
        let revision = self.viewer.snapshot.revision;
        let joins = continues
            && self.property_run.as_ref().is_some_and(|run| {
                run.layer == layer
                    && run.name == name
                    && run.frame == frame
                    && run.revision == revision
            });
        if !joins && self.property_run.take().is_some() {
            self.settle();
        }
        let Some(patch) = patch else {
            return Ok(self.result(None));
        };
        let restored = self
            .property_run
            .as_ref()
            .filter(|run| run.has_value(wire))
            .map(|run| Arc::clone(&run.origin));
        let draft = restored
            .as_ref()
            .map_or_else(|| self.ncf_draft([&patch.document]), Arc::clone);
        let (origin, selection) = self.edit_baseline();
        let transition = self.install_edit(draft)?;
        let revision = transition.1.to_revision;
        if let Some(origin) = restored {
            self.property_run = None;
            self.history.remove_last_document_if(|step| {
                step.files
                    .as_ref()
                    .is_some_and(|before| Arc::ptr_eq(before, &origin))
            });
        } else if let Some(run) = self.property_run.as_mut() {
            run.revision = revision;
        } else {
            self.remember(Arc::clone(&origin), selection);
            if continues {
                self.property_run = Some(PropertyRun {
                    layer,
                    name: name.to_owned(),
                    frame,
                    revision,
                    began: patch.previous,
                    origin,
                });
            }
        }
        Ok(self.result(Some(transition)))
    }
}
