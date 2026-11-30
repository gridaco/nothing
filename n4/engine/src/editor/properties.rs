//! Reading and setting the values of a layer.
//!
//! A pane lists what the table says a layer has and what its file states of
//! each. A value is set by name. Neither side knows how the file spells it:
//! the editor asks the format for the layer and hands it an edit.
use super::{
    Bookmark, Draft, EditResult, EditorError, EditorSession, LayerRef, Target,
    geometry::{self, LayerClock},
};
// TODO(editor): Make rows, a removed layer and a dropped file edits too, so
// their history outlasts a change from outside as a value's does.
use crate::{
    model::{
        Address, EASINGS, Easing, Edit, Key, LayerKind, Node, Property, PropertyId, Stated, Value,
        ValueType, property_named, with_key,
    },
    project::{Drafts, artwork},
};
use serde::Serialize;
use serde_json::Value as Json;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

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

/// A change to the values of one layer as edits, so it can be made again or
/// taken back on a text that has changed since it was made. History keeps
/// one for each such change, beside the film as it was.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ValueEdits {
    file: PathBuf,
    address: Address,
    /// What the layer is, and the names it has before and after the change.
    /// An address is a place among siblings, which an edit from outside can
    /// give to another layer.
    // TODO(editor): Find the layer by its id once the format writes one.
    kind: LayerKind,
    names: Vec<Option<Stated>>,
    /// The edits that put back what the layer stated before.
    pub back: Vec<Edit>,
    /// The edits that make the change.
    pub again: Vec<Edit>,
}

impl ValueEdits {
    /// `edits` to values of a layer that states `node` before them. `None`
    /// where an edit is not to a value, or a value cannot be put back.
    pub fn of(file: PathBuf, layer: &LayerRef, node: &Node, edits: Vec<Edit>) -> Option<Self> {
        let address = Address::place(&layer.layers);
        let mut names = vec![node.stated(PropertyId::Name).cloned()];
        let mut back = Vec::new();
        // The last edit is taken back first.
        for edit in edits.iter().rev() {
            let property = match edit {
                Edit::Set {
                    property, value, ..
                } => {
                    if *property == PropertyId::Name {
                        names.push(Some(Stated::Written(value.clone())));
                    }
                    *property
                }
                Edit::Keys { property, .. } | Edit::Clear { property, .. } => *property,
                Edit::Remove { .. } => return None,
            };
            let node_address = address.clone();
            back.push(match node.stated(property)? {
                Stated::Written(value) => Edit::Set {
                    node: node_address,
                    property,
                    value: value.clone(),
                },
                Stated::Default(_) => Edit::Clear {
                    node: node_address,
                    property,
                },
                Stated::Keyed(keys) => Edit::Keys {
                    node: node_address,
                    property,
                    keys: keys.clone(),
                },
                Stated::Held(_) => return None,
            });
        }
        Some(Self {
            file,
            address,
            kind: node.kind,
            names,
            back,
            again: edits,
        })
    }

    /// The same change, to be made where it was taken back and taken back
    /// where it was made.
    pub fn reversed(self) -> Self {
        Self {
            back: self.again,
            again: self.back,
            ..self
        }
    }

    /// The film `on` with `edits` made to the layer, and the layer as it was
    /// before them. Refused where the layer is gone or another is in its place.
    pub fn made(&self, on: &Drafts, edits: &[Edit]) -> Result<(Draft, Node), String> {
        let Some(bytes) = on.get(&self.file) else {
            return Err("the file the layer was written in is gone".into());
        };
        let art = artwork::read(bytes).map_err(|error| format!("{error:#}"))?;
        let Some(node) = art.node(&self.address) else {
            return Err("the layer is gone".into());
        };
        let name = node.stated(PropertyId::Name).cloned();
        if node.kind != self.kind || !self.names.contains(&name) {
            return Err("another layer is where the layer was".into());
        }
        let text = artwork::apply(bytes, edits).map_err(|error| format!("{error:#}"))?;
        let mut files = Drafts::clone(on);
        files.insert(self.file.clone(), text.into());
        Ok((Arc::new(files), node.clone()))
    }

    /// The same edits as a change to a layer that states `node` before them.
    pub fn rebased(&self, node: &Node) -> Option<Self> {
        let layer = LayerRef {
            occurrence: String::new(),
            layers: self.address.indexes().to_vec(),
        };
        Self::of(self.file.clone(), &layer, node, self.again.clone())
    }
}

/// The replayable value changes of one history step. The caller installs the
/// returned draft only after every layer has been checked and written.
pub(super) struct ValueTransaction(Vec<ValueEdits>);

impl ValueTransaction {
    pub(super) fn new(edits: Vec<ValueEdits>) -> Option<Self> {
        (!edits.is_empty()).then_some(Self(edits))
    }

    pub(super) fn one(edits: ValueEdits) -> Self {
        Self(vec![edits])
    }

    pub(super) fn reversed(self) -> Self {
        Self(self.0.into_iter().rev().map(ValueEdits::reversed).collect())
    }

    pub(super) fn transform_sites(&self) -> Option<BTreeMap<&Path, Vec<&[usize]>>> {
        let mut sites = BTreeMap::<&Path, Vec<&[usize]>>::new();
        for edit in &self.0 {
            for change in &edit.back {
                let property = match change {
                    Edit::Set { property, .. }
                    | Edit::Keys { property, .. }
                    | Edit::Clear { property, .. } => property,
                    Edit::Remove { .. } => return None,
                };
                if !is_transform(*property) {
                    return None;
                }
            }
            let addresses = sites.entry(edit.file.as_path()).or_default();
            let address = edit.address.indexes();
            if !addresses.contains(&address) {
                addresses.push(address);
            }
        }
        Some(sites)
    }

    pub(super) fn undo(&self, on: &Draft) -> Result<Draft, String> {
        self.0.iter().rev().try_fold(Arc::clone(on), |draft, edit| {
            edit.made(&draft, &edit.back).map(|(draft, _)| draft)
        })
    }

    pub(super) fn reapply(&self, on: &Draft) -> Result<(Draft, Self), String> {
        let mut draft = Arc::clone(on);
        let mut rebased = Vec::with_capacity(self.0.len());
        for edit in &self.0 {
            let (next, before) = edit.made(&draft, &edit.again)?;
            rebased.push(
                edit.rebased(&before)
                    .ok_or("a changed value can no longer be restored")?,
            );
            draft = next;
        }
        Ok((draft, Self(rebased)))
    }

    fn advance_scrub(&mut self, edit: Edit) {
        let [change] = self.0.as_mut_slice() else {
            unreachable!("a property scrub has one layer");
        };
        change.again = vec![edit];
    }
}

/// A run of changes to one property that leaves one history entry: a number
/// dragged, or a colour picked through.
pub(super) struct Scrub {
    layer: LayerRef,
    property: PropertyId,
    /// The frame of the film the run sets the value at.
    frame: u32,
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

fn is_transform(property: PropertyId) -> bool {
    matches!(
        property,
        PropertyId::Position
            | PropertyId::Pivot
            | PropertyId::Rotation
            | PropertyId::Skew
            | PropertyId::Scale
    )
}

fn described(node: &Node, clock: &LayerClock, frame: u32) -> Vec<PropertyState> {
    node.values
        .iter()
        .map(|(id, stated)| {
            let property = crate::model::property(*id);
            let (state, value, reason) = match stated {
                Stated::Written(value) => ("written", Some(value.wire()), None),
                Stated::Default(value) => ("default", Some(value.wire()), None),
                // Where the layer does not show, the value it is nearest to.
                Stated::Keyed(_) => (
                    "keyed",
                    stated.at(clock.nearest(frame)).map(|value| value.wire()),
                    None,
                ),
                Stated::Held(reason) => ("held", None, Some(reason.clone())),
            };
            let keys = match stated {
                Stated::Keyed(keys) => keys
                    .iter()
                    .map(|key| KeyState {
                        frame: i64::from(key.frame) + clock.offset,
                        value: key.value.wire(),
                        easing: key.easing.wire(),
                    })
                    .collect(),
                _ => Vec::new(),
            };
            PropertyState {
                name: property.name,
                group: property.group,
                kind: property.kind,
                state,
                value,
                keys,
                reason,
                default: property.default.value().wire(),
                range: property.range,
                unit: property.unit,
                choices: property.choices,
                lines: property.lines,
                canvas_editable: false,
                keyable: property.keyable,
            }
        })
        .collect()
}

/// The edit that gives a property `value` at `local` of the layer's clock:
/// for every frame where it has one value, and as a key where it is keyed. A
/// new key leaves as the key before it does.
pub(super) fn edit_at(
    layer: &LayerRef,
    property: PropertyId,
    stated: &Stated,
    local: u32,
    value: Value,
) -> Edit {
    let node = Address::place(&layer.layers);
    let Stated::Keyed(keys) = stated else {
        return Edit::Set {
            node,
            property,
            value,
        };
    };
    let easing = keys
        .iter()
        .rfind(|key| key.frame <= local)
        .map_or(Easing::Linear, |key| key.easing);
    Edit::Keys {
        node,
        property,
        keys: with_key(
            keys,
            Key {
                frame: local,
                value,
                easing,
            },
        ),
    }
}

/// One property of one layer, as a request about its keys finds it.
struct Found {
    file: PathBuf,
    property: &'static Property,
    /// The layer as its file states it, and this property of it.
    node: Node,
    stated: Stated,
    clock: LayerClock,
}

impl Scrub {
    /// Whether the run can still take a step: nothing else has changed the
    /// film since its last one.
    pub(super) fn open_at(&self, revision: u64) -> bool {
        self.revision == revision
    }

    /// The same run after a change from outside was read in under it: it
    /// goes on from the film as it now is, at the revision that left.
    pub(super) fn carried(self, revision: u64, origin: Draft) -> Self {
        Self {
            revision,
            origin,
            ..self
        }
    }
}

impl Found {
    fn keys(&self) -> Result<&[Key], EditorError> {
        match &self.stated {
            Stated::Keyed(keys) => Ok(keys),
            Stated::Held(reason) => Err(refused("notEditable", reason.clone())),
            _ => Err(refused(
                "notKeyed",
                format!("{} is not keyed", self.property.name),
            )),
        }
    }

    /// The frame of the layer's clock a key at `frame` of the film is at.
    fn local(&self, frame: i64) -> Result<u32, EditorError> {
        u32::try_from(frame - self.clock.offset).map_err(|_| {
            refused(
                "invalidFrame",
                format!("frame {frame} is before the layer's clock starts"),
            )
        })
    }

    /// The key at `frame` of the film.
    fn key(&self, frame: i64) -> Result<&Key, EditorError> {
        let local = self.local(frame)?;
        self.keys()?
            .iter()
            .find(|key| key.frame == local)
            .ok_or_else(|| {
                refused(
                    "unknownKey",
                    format!("{} has no key at frame {frame}", self.property.name),
                )
            })
    }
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

    /// The clock of a layer against the film's.
    pub(super) fn clock_of(&self, layer: &LayerRef) -> Result<LayerClock, EditorError> {
        geometry::layer_clock(self.project(), self.inspection(), layer)
            .ok_or_else(|| refused("invalidTarget", "unknown layer"))
    }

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
            let (file, node) = self.authored_layer(layer)?;
            let clock = self.clock_of(layer)?;
            let mut properties = described(&node, &clock, frame);
            if matches!(
                node.stated(PropertyId::Copy),
                Some(Stated::Written(Value::Text(_)))
            ) && let Some(copy) = properties
                .iter_mut()
                .find(|property| property.name == "copy")
            {
                copy.canvas_editable = self.can_edit_copy_on_canvas(frame, layer, &file);
            }
            Ok::<_, EditorError>(LayerProperties {
                layer: layer.clone(),
                kind: node.kind,
                properties,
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

    fn found(&self, layer: &LayerRef, name: &str) -> Result<Found, EditorError> {
        let Some(property) = property_named(name) else {
            return Err(refused(
                "unknownProperty",
                format!("no property is named {name}"),
            ));
        };
        if !self.valid_target(&Target::Layer {
            layer: layer.clone(),
        }) {
            return Err(refused("invalidTarget", "unknown target"));
        }
        let (file, node) = self.authored_layer(layer)?;
        let Some(stated) = node.stated(property.id).cloned() else {
            return Err(refused(
                "unknownProperty",
                format!("the layer has no {name}"),
            ));
        };
        Ok(Found {
            file,
            property,
            node,
            stated,
            clock: self.clock_of(layer)?,
        })
    }

    /// Make one edit to a value of a layer, as one step of history.
    fn edit_value(
        &mut self,
        layer: &LayerRef,
        found: Found,
        edit: Edit,
    ) -> Result<EditResult, EditorError> {
        let Found {
            file,
            node,
            property,
            ..
        } = found;
        let bytes = self
            .working
            .get(&file)
            .ok_or_else(|| refused("notEditable", "the artwork file is not part of the edit"))?;
        let text = artwork::apply(bytes, std::slice::from_ref(&edit))
            .map_err(|error| refused("invalidValue", format!("{error:#}")))?;
        let mut files = Drafts::clone(&self.working);
        files.insert(file.clone(), text.into());
        let draft: Draft = Arc::new(files);
        if draft == self.working {
            return Ok(self.result(None));
        }
        let (previous, selection) = self.edit_baseline();
        let transition = self.install_value_edit(draft, &file, layer, property.id)?;
        self.remember(
            previous,
            selection,
            ValueEdits::of(file, layer, &node, vec![edit]),
        );
        Ok(self.result(Some(transition)))
    }

    /// Switch the keys of a property on or off. Switched on, it takes one
    /// key at `frame` with the value it has. Switched off, it keeps the
    /// value it has at `frame` for every frame, and its keys go.
    pub(super) fn set_keyed(
        &mut self,
        layer: LayerRef,
        name: &str,
        keyed: bool,
        frame: u32,
    ) -> Result<EditResult, EditorError> {
        self.frame_in_project(frame)?;
        let found = self.found(&layer, name)?;
        let node = Address::place(&layer.layers);
        let property = found.property.id;
        let edit = match (&found.stated, keyed) {
            (Stated::Held(reason), _) => return Err(refused("notEditable", reason.clone())),
            (Stated::Keyed(_), true) | (Stated::Written(_) | Stated::Default(_), false) => {
                return Ok(self.result(None));
            }
            (Stated::Written(value) | Stated::Default(value), true) => {
                if !found.property.keyable {
                    return Err(refused("notEditable", format!("{name} cannot be keyed")));
                }
                let Some(local) = found.clock.local(frame) else {
                    return Err(refused(
                        "notEditable",
                        format!("the layer does not show at frame {frame}"),
                    ));
                };
                Edit::Keys {
                    node,
                    property,
                    keys: vec![Key {
                        frame: local,
                        value: value.clone(),
                        easing: Easing::Linear,
                    }],
                }
            }
            (Stated::Keyed(_), false) => Edit::Set {
                node,
                property,
                value: found
                    .stated
                    .at(found.clock.nearest(frame))
                    .expect("a keyed value has a key"),
            },
        };
        self.edit_value(&layer, found, edit)
    }

    /// Move the key at `frame` of the film to `to`. A key that stands there
    /// is replaced, as it is in Premiere and After Effects.
    pub(super) fn move_key(
        &mut self,
        layer: LayerRef,
        name: &str,
        frame: i64,
        to: i64,
    ) -> Result<EditResult, EditorError> {
        let found = self.found(&layer, name)?;
        let key = found.key(frame)?.clone();
        let to = found.local(to)?;
        if to == key.frame {
            return Ok(self.result(None));
        }
        let rest: Vec<Key> = found
            .keys()?
            .iter()
            .filter(|other| other.frame != key.frame)
            .cloned()
            .collect();
        let edit = Edit::Keys {
            node: Address::place(&layer.layers),
            property: found.property.id,
            keys: with_key(&rest, Key { frame: to, ..key }),
        };
        self.edit_value(&layer, found, edit)
    }

    /// Take the key at `frame` of the film away. The last key of a value
    /// leaves the value it held, for every frame.
    pub(super) fn remove_key(
        &mut self,
        layer: LayerRef,
        name: &str,
        frame: i64,
    ) -> Result<EditResult, EditorError> {
        let found = self.found(&layer, name)?;
        let key = found.key(frame)?.clone();
        let rest: Vec<Key> = found
            .keys()?
            .iter()
            .filter(|other| other.frame != key.frame)
            .cloned()
            .collect();
        let node = Address::place(&layer.layers);
        let property = found.property.id;
        let edit = if rest.is_empty() {
            Edit::Set {
                node,
                property,
                value: key.value,
            }
        } else {
            Edit::Keys {
                node,
                property,
                keys: rest,
            }
        };
        self.edit_value(&layer, found, edit)
    }

    /// Choose how the value leaves the key at `frame` of the film.
    pub(super) fn set_easing(
        &mut self,
        layer: LayerRef,
        name: &str,
        frame: i64,
        wire: &Json,
    ) -> Result<EditResult, EditorError> {
        let wrong = |reason: String| refused("invalidValue", reason);
        let Some(easing) = Easing::from_wire(wire) else {
            let names: Vec<&str> = EASINGS.iter().map(|(name, _)| *name).collect();
            return Err(wrong(format!(
                "an easing is one of {}, or a cubic of four numbers",
                names.join(", ")
            )));
        };
        easing.check().map_err(wrong)?;
        let found = self.found(&layer, name)?;
        let key = found.key(frame)?.clone();
        let edit = Edit::Keys {
            node: Address::place(&layer.layers),
            property: found.property.id,
            keys: with_key(found.keys()?, Key { easing, ..key }),
        };
        self.edit_value(&layer, found, edit)
    }

    /// Give one property of one layer a value, as one edit. A keyed property
    /// takes it as a key at `frame`. With `continues`, the edit joins the run
    /// of changes to the same property before it, and the whole run is one
    /// step of history.
    pub(super) fn set_property(
        &mut self,
        layer: LayerRef,
        name: &str,
        wire: &Json,
        continues: bool,
        frame: u32,
        selection_before: Option<Bookmark>,
    ) -> Result<EditResult, EditorError> {
        self.frame_in_project(frame)?;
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
        let Some(stated) = node.stated(property.id).cloned() else {
            return Err(refused(
                "unknownProperty",
                format!("the layer has no {name}"),
            ));
        };
        // A key is set on the layer's own clock, which runs while it shows.
        let local = match &stated {
            Stated::Held(reason) => return Err(refused("notEditable", reason.clone())),
            Stated::Keyed(_) => self.clock_of(&layer)?.local(frame).ok_or_else(|| {
                refused(
                    "notEditable",
                    format!("the layer does not show at frame {frame}"),
                )
            })?,
            Stated::Written(_) | Stated::Default(_) => 0,
        };
        let began = stated.at(local).expect("a value that is not held");
        let now = self.viewer.snapshot.revision;
        let joins = |run: &Scrub| {
            continues
                && run.layer == layer
                && run.property == property.id
                && run.frame == frame
                && run.revision == now
        };
        let run = self.scrub.take().filter(joins);
        let mut made = None;
        let draft: Draft = match &run {
            // Back at the value the run began with, the text is as it was
            // then, as a pointer returned to where a drag began leaves it.
            Some(run) if run.began == value => Arc::clone(&run.origin),
            _ => {
                let edit = edit_at(&layer, property.id, &stated, local, value);
                let bytes = self.working.get(&file).expect("the layer was read from it");
                let text = match artwork::apply(bytes, std::slice::from_ref(&edit)) {
                    Ok(text) => text,
                    Err(error) => {
                        self.scrub = run;
                        return Err(wrong(format!("{error:#}")));
                    }
                };
                let mut files = Drafts::clone(&self.working);
                files.insert(file.clone(), text.into());
                made = Some(edit);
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
        self.reset_viewport_input();
        let selection = run
            .is_none()
            .then(|| selection_before.unwrap_or_else(|| self.selection_bookmark()));
        let transition = match self.install_value_edit(draft, &file, &layer, property.id) {
            Ok(transition) => transition,
            Err(error) => {
                self.scrub = run;
                return Err(error);
            }
        };
        if let Some(selection) = selection {
            let values = made.and_then(|edit| ValueEdits::of(file, &layer, &node, vec![edit]));
            self.remember(Arc::clone(&origin), selection, values);
        } else if self.working == origin {
            // The run came back to where it began, so it left nothing to undo.
            self.history
                .take_last_document_if(|step| step.files.as_ref() == Some(&origin));
            return Ok(self.result(Some(transition)));
        } else if let Some(edit) = made
            && let Some(values) = self
                .history
                .last_document_mut()
                .and_then(|step| step.values.as_mut())
        {
            // The entry of the run makes the value the run has come to.
            values.advance_scrub(edit);
        }
        if continues {
            self.scrub = Some(Scrub {
                layer,
                property: property.id,
                frame,
                revision: self.viewer.snapshot.revision,
                origin,
                began,
            });
        }
        Ok(self.result(Some(transition)))
    }

    fn install_value_edit(
        &mut self,
        draft: Draft,
        file: &Path,
        layer: &LayerRef,
        property: PropertyId,
    ) -> Result<(crate::Frame, crate::RevisionChange), EditorError> {
        if is_transform(property) {
            self.install_artwork_edit(
                draft,
                &BTreeMap::from([(file, vec![layer.layers.as_slice()])]),
            )
        } else {
            self.install_edit(draft)
        }
    }
}
