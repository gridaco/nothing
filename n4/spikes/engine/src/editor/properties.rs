//! Reading and setting the values of a layer.
//!
//! A pane lists what the table says a layer has and what its file states of
//! each. A value is set by name. Neither side knows how the file spells it:
//! the editor asks the format for the layer and hands it an edit.
use super::{Draft, EditResult, EditorError, EditorSession, LayerRef, Target};
use crate::{
    model::{Address, Edit, LayerKind, Node, PropertyId, Stated, Value, ValueType, property_named},
    project::{Drafts, artwork},
};
use serde::Serialize;
use serde_json::Value as Json;
use std::{path::PathBuf, sync::Arc};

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
    /// states none. `keyed` where it changes over time and `held` where it
    /// cannot be read or set here: neither has a value, and neither can be set.
    pub state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Json>,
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
    pub keyable: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerProperties {
    pub layer: LayerRef,
    pub kind: LayerKind,
    pub properties: Vec<PropertyState>,
}

/// A run of changes to one property that leaves one history entry: a number
/// dragged, or a colour picked through.
pub(super) struct Scrub {
    layer: LayerRef,
    property: PropertyId,
    /// The revision the last step left. Any other edit ends the run.
    revision: u64,
    /// The working text when the run began.
    origin: Draft,
    /// The value the property had then.
    began: Value,
}

fn refused(code: &'static str, message: impl Into<String>) -> EditorError {
    EditorError::new(code, message)
}

fn described(node: &Node) -> Vec<PropertyState> {
    node.values
        .iter()
        .map(|(id, stated)| {
            let property = crate::model::property(*id);
            let (state, value, reason) = match stated {
                Stated::Written(value) => ("written", Some(value.wire()), None),
                Stated::Default(value) => ("default", Some(value.wire()), None),
                Stated::Keyed => ("keyed", None, None),
                Stated::Held(reason) => ("held", None, Some(reason.clone())),
            };
            PropertyState {
                name: property.name,
                group: property.group,
                kind: property.kind,
                state,
                value,
                reason,
                default: property.default.value().wire(),
                range: property.range,
                unit: property.unit,
                choices: property.choices,
                lines: property.lines,
                keyable: property.keyable,
            }
        })
        .collect()
}

impl EditorSession {
    /// The artwork file a layer is written in, by the definition its use places.
    pub(super) fn artwork_of(&self, layer: &LayerRef) -> Result<(String, PathBuf), EditorError> {
        let document = &self.viewer.snapshot.document;
        let key = self
            .inspection()
            .placement(&layer.occurrence)
            .and_then(|placement| placement.definition.clone());
        key.and_then(|key| {
            let file = document.detail_source(&key)?;
            (file.extension()? == "xml").then(|| (key, file.to_path_buf()))
        })
        .ok_or_else(|| refused("notEditable", "the layer is not written in an artwork file"))
    }

    /// A layer as its file states it in the working edit, with the file.
    pub(super) fn authored_layer(&self, layer: &LayerRef) -> Result<(PathBuf, Node), EditorError> {
        let (_, file) = self.artwork_of(layer)?;
        let bytes = self
            .working
            .get(&file)
            .ok_or_else(|| refused("notEditable", "the artwork file is not part of the edit"))?;
        let art = artwork::read(bytes).map_err(EditorError::operation)?;
        let node = art
            .node(&Address::place(&layer.layers))
            .cloned()
            .ok_or_else(|| refused("invalidTarget", "unknown layer"))?;
        Ok((file, node))
    }

    /// The properties of `layer`, or of each selected layer. A layer that is
    /// not written in an artwork file has none to list and is left out.
    pub(super) fn properties(
        &self,
        layer: Option<LayerRef>,
    ) -> Result<Vec<LayerProperties>, EditorError> {
        let listed = |layer: &LayerRef| {
            let (_, node) = self.authored_layer(layer)?;
            Ok(LayerProperties {
                layer: layer.clone(),
                kind: node.kind,
                properties: described(&node),
            })
        };
        if let Some(layer) = layer {
            if !self.valid_target(&Target::Layer {
                layer: layer.clone(),
            }) {
                return Err(refused("invalidTarget", "unknown target"));
            }
            return Ok(vec![listed(&layer)?]);
        }
        Ok(self
            .selections
            .iter()
            .filter_map(|target| match target {
                Target::Layer { layer } => listed(layer).ok(),
                _ => None,
            })
            .collect())
    }

    /// Give one property of one layer a value, as one edit. With `continues`,
    /// the edit joins the run of changes to the same property before it, and
    /// the whole run is one step of history.
    pub(super) fn set_property(
        &mut self,
        layer: LayerRef,
        name: &str,
        wire: &Json,
        continues: bool,
    ) -> Result<EditResult, EditorError> {
        let Some(property) = property_named(name) else {
            return Err(refused(
                "unknownProperty",
                format!("no property is named {name}"),
            ));
        };
        let wrong = |reason: String| refused("invalidValue", reason);
        // The row says what shape the value has before the layer is looked at.
        let Some(value) = Value::from_wire(property.kind, wire) else {
            return Err(wrong(format!("{name} takes {}", property.kind.described())));
        };
        property.check(&value).map_err(wrong)?;
        if !self.valid_target(&Target::Layer {
            layer: layer.clone(),
        }) {
            return Err(refused("invalidTarget", "unknown target"));
        }
        let (file, node) = self.authored_layer(&layer)?;
        let began = match node.stated(property.id) {
            None => {
                return Err(refused(
                    "unknownProperty",
                    format!("the layer has no {name}"),
                ));
            }
            Some(Stated::Keyed) => {
                return Err(refused(
                    "notEditable",
                    format!("{name} is keyed, and keys cannot be edited here yet"),
                ));
            }
            Some(Stated::Held(reason)) => return Err(refused("notEditable", reason.clone())),
            Some(Stated::Written(value) | Stated::Default(value)) => value.clone(),
        };
        let now = self.viewer.snapshot.revision;
        let joins = |run: &Scrub| {
            continues && run.layer == layer && run.property == property.id && run.revision == now
        };
        let run = self.scrub.take().filter(joins);
        let draft: Draft = match &run {
            // Back at the value the run began with, the text is as it was
            // then, as a pointer returned to where a drag began leaves it.
            Some(run) if run.began == value => Arc::clone(&run.origin),
            _ => {
                let edit = Edit::Set {
                    node: Address::place(&layer.layers),
                    property: property.id,
                    value,
                };
                let bytes = self.working.get(&file).expect("the layer was read from it");
                let text = match artwork::apply(bytes, &[edit]) {
                    Ok(text) => text,
                    Err(error) => {
                        self.scrub = run;
                        return Err(wrong(format!("{error:#}")));
                    }
                };
                let mut files = Drafts::clone(&self.working);
                files.insert(file, text.into());
                Arc::new(files)
            }
        };
        if draft == self.working {
            self.scrub = run;
            return Ok(self.result(None));
        }
        let (origin, began) = match &run {
            Some(run) => (Arc::clone(&run.origin), run.began.clone()),
            None => (Arc::clone(&self.working), began),
        };
        let transition = match self.install_edit(draft) {
            Ok(transition) => transition,
            Err(error) => {
                self.scrub = run;
                return Err(error);
            }
        };
        if run.is_none() {
            self.undo.push(Arc::clone(&origin));
            self.redo.clear();
        } else if self.working == origin {
            // The run came back to where it began, so it left nothing to undo.
            if self.undo.last() == Some(&origin) {
                self.undo.pop();
            }
            return Ok(self.result(Some(transition)));
        }
        if continues {
            self.scrub = Some(Scrub {
                layer,
                property: property.id,
                revision: self.viewer.snapshot.revision,
                origin,
                began,
            });
        }
        Ok(self.result(Some(transition)))
    }
}
