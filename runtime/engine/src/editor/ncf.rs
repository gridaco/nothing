mod animation;
pub(super) mod points;
use super::{
    Bookmark, Draft, EditResult, EditorError, EditorSession, LayerRef,
    properties::{LayerProperties, PropertyState},
};
use crate::{
    model::{LayerKind, ValueType},
    project::Drafts,
    render::ncf::POSE_ATTRIBUTES,
};
use nothing_format::ncf::{ExactTime, NcfDocument, ScalarKeyframe, UnqualifiedAttributes, node_at};
use roxmltree::Node;
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

pub(super) type NcfDocuments = BTreeMap<PathBuf, NcfDocument>;

pub(super) enum PoseWrite {
    Base,
    GuardedAtPlayhead,
    MoveAtPlayhead,
}

pub(super) struct KeyedMove {
    pub time: ExactTime,
    pub affected_frames: [u32; 2],
}

pub(super) struct PropertyPatch {
    pub document: NcfDocument,
    pub previous: Value,
}

#[derive(Clone, Copy)]
struct NumberProperty {
    name: &'static str,
    default: Option<f64>,
    range: Option<[f64; 2]>,
}

pub(super) fn boxed_dimensions(geometry: Node<'_, '_>) -> Option<[Option<&'static str>; 2]> {
    match geometry.tag_name().name() {
        "rect" => Some([Some("width"), Some("height")]),
        "circle" => Some([Some("r"), None]),
        "ellipse" => Some([Some("rx"), Some("ry")]),
        _ => None,
    }
}

fn boxed_properties(geometry: Node<'_, '_>) -> impl Iterator<Item = NumberProperty> {
    let dimensions = boxed_dimensions(geometry);
    dimensions
        .into_iter()
        .flatten()
        .flatten()
        .map(|name| NumberProperty {
            name,
            default: None,
            range: Some([0., f64::from(f32::MAX)]),
        })
        .chain(
            [
                ("anchor-u", 0.5),
                ("anchor-v", 0.5),
                ("offset-x", 0.),
                ("offset-y", 0.),
            ]
            .into_iter()
            .filter(move |_| dimensions.is_some())
            .map(|(name, default)| NumberProperty {
                name,
                default: Some(default),
                range: None,
            }),
        )
}

const OPACITY: NumberProperty = NumberProperty {
    name: "opacity",
    default: Some(1.),
    range: Some([0., 1.]),
};

pub(super) fn geometry_of<'a, 'input>(shape: Node<'a, 'input>) -> Option<Node<'a, 'input>> {
    shape.children().find(|node| {
        node.is_element()
            && matches!(
                node.tag_name().name(),
                "rect"
                    | "circle"
                    | "ellipse"
                    | "line"
                    | "path"
                    | "polygon"
                    | "polyline"
                    | "text"
                    | "boolean"
            )
    })
}

fn pose_properties() -> impl Iterator<Item = NumberProperty> {
    POSE_ATTRIBUTES
        .into_iter()
        .map(|(name, default)| NumberProperty {
            name,
            default: Some(default),
            range: None,
        })
}

fn spatial_properties(
    owner: Node<'_, '_>,
    viewport: [f64; 2],
) -> Option<impl Iterator<Item = (NumberProperty, &'static str)>> {
    let properties: &[(&'static str, f64, &'static str)] = match owner.tag_name().name() {
        "camera" if owner.unqualified_attribute("projection") == Some("perspective") => &[
            ("position-x", 0., "Transform"),
            ("position-y", 0., "Transform"),
            ("position-z", 1000., "Transform"),
            ("rotate-x", 0., "Transform"),
            ("rotate-y", 0., "Transform"),
            ("roll", 0., "Transform"),
            ("clip-near", 0.1, "Optics"),
            ("clip-far", 100000., "Optics"),
            ("focal-length-mm", 50., "Optics"),
            ("sensor-width-mm", 36., "Optics"),
            ("f-stop", 0., "Optics"),
            ("focus-distance", 1000., "Optics"),
        ],
        "plane" => &[
            ("translate-x", 0., "Transform"),
            ("translate-y", 0., "Transform"),
            ("translate-z", 0., "Transform"),
            ("rotate-x", 0., "Transform"),
            ("rotate-y", 0., "Transform"),
            ("rotate", 0., "Transform"),
        ],
        _ => return None,
    };
    Some(properties.iter().map(move |&(name, default, group)| {
        let default = match name {
            "position-x" => viewport[0] / 2.,
            "position-y" => viewport[1] / 2.,
            _ => default,
        };
        (
            NumberProperty {
                name,
                default: Some(default),
                range: None,
            },
            group,
        )
    }))
}

fn is_animated(owner: Node<'_, '_>, name: &str) -> bool {
    owner.children().any(|child| {
        child.has_tag_name("animate") && child.unqualified_attribute("attributeName") == Some(name)
    })
}

fn number_value(owner: Node<'_, '_>, property: &NumberProperty) -> Option<f64> {
    owner
        .unqualified_attribute(property.name)
        .and_then(|value| value.parse().ok())
        .or(property.default)
}

fn describe(
    owner: Node<'_, '_>,
    property: &NumberProperty,
    group: &'static str,
    clock: &animation::Clock,
    frame: u32,
) -> Result<PropertyState, EditorError> {
    let unit = match (owner.tag_name().name(), group, property.name) {
        (_, _, "focal-length-mm" | "sensor-width-mm") => Some("mm"),
        (_, _, "rotate" | "skew-x" | "rotate-x" | "rotate-y" | "roll") => Some("deg"),
        ("plane", _, _) => None,
        (_, _, "anchor-u" | "anchor-v") => None,
        (_, "Geometry", _) | (_, _, "translate-x" | "translate-y" | "pivot-x" | "pivot-y") => {
            Some("px")
        }
        _ => None,
    };
    let tracks = animation::track_count(owner, property.name);
    let (state, value, keys, outgoing_key_frame, reason) = match tracks {
        0 => (
            if owner.has_unqualified_attribute(property.name) {
                "written"
            } else {
                "default"
            },
            number_value(owner, property),
            vec![],
            None,
            None,
        ),
        1 => {
            let sampled = clock.sample(owner, *property, frame)?;
            let keys = clock.keys(owner, property.name)?;
            let outgoing_key_frame = clock.outgoing_key_frame(owner, property.name, frame)?;
            ("keyed", Some(sampled), keys, outgoing_key_frame, None)
        }
        _ => (
            "held",
            None,
            vec![],
            None,
            Some("This property has multiple NCF animation tracks.".into()),
        ),
    };
    Ok(PropertyState {
        name: property.name,
        group,
        kind: ValueType::Number,
        state,
        value: value.map(|number| json!(number)),
        keys,
        outgoing_key_frame,
        reason,
        default: json!(property.default),
        range: property.range,
        unit,
        choices: &[],
        lines: false,
        canvas_editable: false,
        keyable: tracks <= 1,
    })
}

pub(super) fn copy_refusal(owner: Node<'_, '_>) -> Option<&'static str> {
    if is_animated(owner, "value") {
        Some("Edit the NCF text's animation keys in the source.")
    } else if owner.children().any(|child| child.has_tag_name("span"))
        || owner.children().filter(Node::is_text).nth(1).is_some()
    {
        Some("Edit the intended text range in the NCF source.")
    } else {
        None
    }
}

fn copy_value<'a>(owner: Node<'a, '_>) -> &'a str {
    owner
        .children()
        .find(Node::is_text)
        .and_then(|node| node.text())
        .unwrap_or_default()
}

fn describe_copy(owner: Node<'_, '_>, canvas_visible: bool) -> PropertyState {
    let reason = copy_refusal(owner);
    PropertyState {
        name: "copy",
        group: "Text",
        kind: ValueType::Text,
        state: if reason.is_some() { "held" } else { "written" },
        value: reason.is_none().then(|| json!(copy_value(owner))),
        keys: vec![],
        outgoing_key_frame: None,
        reason: reason.map(str::to_owned),
        default: json!(""),
        range: None,
        unit: None,
        choices: &[],
        lines: true,
        canvas_editable: reason.is_none() && canvas_visible,
        keyable: false,
    }
}

pub(super) fn child_address(address: &[usize], child: Node<'_, '_>) -> Vec<usize> {
    let mut elements = address.to_vec();
    elements.push(
        child
            .prev_siblings()
            .skip(1)
            .filter(Node::is_element)
            .count(),
    );
    elements
}

pub(super) fn top_drawable_index(root: Node<'_, '_>, element_index: usize) -> usize {
    root.children()
        .filter(Node::is_element)
        .take(element_index)
        .filter(|node| matches!(node.tag_name().name(), "shape" | "group" | "sequence"))
        .count()
}

fn locator_properties(owner: Node<'_, '_>) -> impl Iterator<Item = NumberProperty> {
    ["u", "v", "along", "vertex"]
        .into_iter()
        .filter(move |name| owner.has_unqualified_attribute(name))
        .map(|name| NumberProperty {
            name,
            default: None,
            range: None,
        })
}

fn numeric_target<'a, 'input>(
    owner: Node<'a, 'input>,
    name: &str,
    viewport: [f64; 2],
) -> Result<(Node<'a, 'input>, NumberProperty), EditorError> {
    if let Some(mut properties) = spatial_properties(owner, viewport) {
        properties
            .find(|(property, _)| property.name == name)
            .map(|(property, _)| (owner, property))
            .ok_or_else(|| unknown_property(name))
    } else if name == OPACITY.name {
        Ok((owner, OPACITY))
    } else if let Some(property) = pose_properties()
        .chain(locator_properties(owner))
        .find(|property| property.name == name)
    {
        Ok((owner, property))
    } else if let Some(geometry) = geometry_of(owner)
        && let Some(property) = boxed_properties(geometry).find(|property| property.name == name)
    {
        Ok((geometry, property))
    } else {
        Err(unknown_property(name))
    }
}

fn unknown_property(name: &str) -> EditorError {
    EditorError::new("unknownProperty", format!("this NCF layer has no {name}"))
}

fn transform_tracks<'a, 'input>(
    owner: Node<'a, 'input>,
    name: &'static str,
) -> impl Iterator<Item = Node<'a, 'input>> {
    owner.children().filter(move |child| {
        child.has_tag_name("animate") && child.unqualified_attribute("attributeName") == Some(name)
    })
}

fn editable_transform_keys(
    clock: &animation::Clock,
    owner: Node,
    name: &'static str,
    time: Option<&ExactTime>,
) -> Option<Vec<ScalarKeyframe>> {
    let mut tracks = transform_tracks(owner, name);
    let Some(track) = tracks.next() else {
        return Some(Vec::new());
    };
    let time = time?;
    if tracks.next().is_some()
        || track
            .unqualified_attribute("repeatCount")
            .is_some_and(|count| count.parse::<u32>() != Ok(1))
    {
        return None;
    }
    let keys = clock.scalar_keys(owner, name).ok()?;
    let (first, last) = (keys.first()?, keys.last()?);
    (&first.time <= time
        && (time < &last.time
            || (time == &last.time && track.unqualified_attribute("fill") == Some("freeze"))))
    .then_some(keys)
}

fn edit_number(
    document: &NcfDocument,
    elements: &[usize],
    target: Node<'_, '_>,
    property: NumberProperty,
    wire: &Value,
    clock: &animation::Clock,
    frame: u32,
) -> Result<Option<PropertyPatch>, EditorError> {
    let name = property.name;
    let number = wire
        .as_f64()
        .filter(|v| (*v as f32).is_finite())
        .ok_or_else(|| {
            EditorError::new(
                "invalidValue",
                format!("{name} takes a finite number in native range"),
            )
        })?;
    if let Some([min, max]) = property.range
        && !(min..=max).contains(&number)
    {
        return Err(EditorError::new(
            "invalidValue",
            format!("{name} must be in [{min}, {max}]"),
        ));
    }
    let (previous, patched) = match animation::track_count(target, name) {
        0 => {
            let previous = number_value(target, &property);
            if previous == Some(number) {
                return Ok(None);
            }
            (
                previous,
                document.edit_attributes(elements, &[(name, &number.to_string())]),
            )
        }
        1 => {
            let at = clock.edit_time(frame)?;
            let previous = clock.sample(target, property, frame)?;
            (
                Some(previous),
                document.edit_scalar_animation(
                    elements,
                    name,
                    clock.project_rate(),
                    nothing_format::ncf::ScalarAnimationEdit::Set { at, value: number },
                ),
            )
        }
        _ => {
            return Err(EditorError::new(
                "notEditable",
                "This property has multiple NCF animation tracks.",
            ));
        }
    };
    let document_after = patched.map_err(EditorError::operation)?;
    Ok(
        (document_after.source() != document.source()).then(|| PropertyPatch {
            document: document_after,
            previous: json!(previous),
        }),
    )
}

fn edit_copy(
    document: &NcfDocument,
    address: &[usize],
    owner: Node<'_, '_>,
    wire: &Value,
) -> Result<Option<PropertyPatch>, EditorError> {
    let text = geometry_of(owner)
        .filter(|geometry| geometry.has_tag_name("text"))
        .ok_or_else(|| EditorError::new("unknownProperty", "this NCF layer has no copy"))?;
    if let Some(reason) = copy_refusal(text) {
        return Err(EditorError::new("notEditable", reason));
    }
    let value = wire
        .as_str()
        .ok_or_else(|| EditorError::new("invalidValue", "copy takes a string"))?;
    let previous = copy_value(text);
    if previous == value {
        return Ok(None);
    }
    document
        .edit_copy(&child_address(address, text), value)
        .map(|document| {
            Some(PropertyPatch {
                document,
                previous: json!(previous),
            })
        })
        .map_err(EditorError::operation)
}

impl EditorSession {
    pub(super) fn ncf_document(&self, occurrence: &str) -> Option<&NcfDocument> {
        let key = self
            .inspection()
            .placement(occurrence)?
            .definition
            .as_deref()?;
        self.viewer.snapshot.document.ncf_source(key)
    }

    fn ncf_viewport(&self, document: &NcfDocument) -> Result<[f64; 2], EditorError> {
        document
            .viewport()
            .map(|viewport| viewport.unwrap_or(self.project().size.map(f64::from)))
            .map_err(EditorError::operation)
    }

    pub(super) fn ncf_properties(
        &self,
        layer: &LayerRef,
        frame: u32,
    ) -> Option<Result<LayerProperties, EditorError>> {
        let document = self.ncf_document(&layer.occurrence)?;
        Some((|| {
            let xml = document.xml();
            let owner = node_at(&xml, &layer.layers).map_err(EditorError::operation)?;
            let clock = self.ncf_clock(layer, owner)?;
            if let Some(fields) = spatial_properties(owner, self.ncf_viewport(document)?) {
                let properties = fields
                    .map(|(property, group)| describe(owner, &property, group, &clock, frame))
                    .collect::<Result<_, _>>()?;
                return Ok(LayerProperties {
                    layer: layer.clone(),
                    kind: LayerKind::Group,
                    properties,
                });
            }
            let mut properties = pose_properties()
                .map(|property| describe(owner, &property, "Transform", &clock, frame))
                .collect::<Result<Vec<_>, _>>()?;
            properties.push(describe(owner, &OPACITY, "Appearance", &clock, frame)?);
            for property in locator_properties(owner) {
                properties.push(describe(owner, &property, "Attachment", &clock, frame)?);
            }
            let kind = match geometry_of(owner) {
                Some(geometry) if boxed_dimensions(geometry).is_some() => {
                    for property in boxed_properties(geometry) {
                        properties.push(describe(geometry, &property, "Geometry", &clock, frame)?);
                    }
                    if geometry.has_tag_name("rect") {
                        LayerKind::Rect
                    } else {
                        LayerKind::Path
                    }
                }
                Some(geometry) if geometry.has_tag_name("text") => {
                    properties.push(describe_copy(geometry, clock.shows(frame)));
                    LayerKind::Text
                }
                Some(_) => LayerKind::Path,
                None => LayerKind::Group,
            };
            Ok(LayerProperties {
                layer: layer.clone(),
                kind,
                properties,
            })
        })())
    }

    pub(super) fn ncf_property_patch(
        &self,
        layer: &LayerRef,
        name: &str,
        wire: &Value,
        frame: u32,
    ) -> Result<Option<PropertyPatch>, EditorError> {
        let document = self.ncf_document(&layer.occurrence).ok_or_else(|| {
            EditorError::new("notEditable", "the occurrence does not place an NCF scene")
        })?;
        let xml = document.xml();
        let owner = node_at(&xml, &layer.layers).map_err(EditorError::operation)?;
        if name == "copy" {
            edit_copy(document, &layer.layers, owner, wire)
        } else {
            let (target, property) = numeric_target(owner, name, self.ncf_viewport(document)?)?;
            let address = if target == owner {
                layer.layers.clone()
            } else {
                child_address(&layer.layers, target)
            };
            let clock = self.ncf_clock(layer, owner)?;
            edit_number(document, &address, target, property, wire, &clock, frame)
        }
    }

    pub(super) fn is_single_artwork_occurrence(
        &self,
        layer: &LayerRef,
        file: &std::path::Path,
    ) -> bool {
        #[cfg(unix)]
        if self.viewer.snapshot.inputs.has_artwork_alias(file) {
            return false;
        }
        let inspection = self.inspection();
        inspection
            .placement(&layer.occurrence)
            .and_then(|placement| placement.definition.as_deref())
            .is_some_and(|definition| inspection.uses(definition).len() == 1)
            && !self.project().ncf_has_reference(file)
    }

    pub(super) fn transform_edit_time(
        &self,
        layer: &LayerRef,
        frame: u32,
    ) -> Result<ExactTime, EditorError> {
        let document = self
            .ncf_document(&layer.occurrence)
            .expect("NCF transform layer");
        let xml = document.xml();
        let owner = node_at(&xml, &layer.layers).map_err(EditorError::operation)?;
        self.ncf_clock(layer, owner)?.edit_time(frame)
    }

    pub(super) fn transform_field_editable(
        &self,
        layer: &LayerRef,
        owner: Node<'_, '_>,
        target: Node<'_, '_>,
        name: &'static str,
        time: Option<&ExactTime>,
    ) -> bool {
        if transform_tracks(target, name).next().is_none() {
            return true;
        }
        self.ncf_clock(layer, owner)
            .is_ok_and(|clock| editable_transform_keys(&clock, target, name, time).is_some())
    }

    pub(super) fn keyed_move_scope(
        &self,
        layer: &LayerRef,
        document: &NcfDocument,
        owner: Node,
        frame: u32,
    ) -> Option<KeyedMove> {
        if !self.is_single_artwork_occurrence(layer, document.path()) {
            return None;
        }
        let clock = self.ncf_clock(layer, owner).ok()?;
        let time = clock.edit_time(frame).ok()?;
        let [mut start, mut end] = clock.guards(frame);
        for name in ["translate-x", "translate-y"] {
            let keys = editable_transform_keys(&clock, owner, name, Some(&time))?;
            if let Some(prior) = keys.iter().rev().find(|key| key.time < time) {
                start = start.min(prior.time.clone());
            }
            if let Some(next) = keys.iter().find(|key| time < key.time) {
                end = end.max(next.time.clone());
            } else if keys.last().is_some_and(|last| last.time == time) {
                // A change to an eligible terminal key also changes its frozen tail.
                end = end.max(clock.visible_end());
            }
        }
        Some(KeyedMove {
            time,
            affected_frames: clock.covering_frames(&start, &end),
        })
    }

    pub(super) fn boxed_affected_frames(
        &self,
        layer: &LayerRef,
        owner: Node<'_, '_>,
        geometry: Node<'_, '_>,
        geometry_fields: impl Iterator<Item = &'static str>,
        frame: u32,
    ) -> Result<[u32; 2], EditorError> {
        let clock = self.ncf_clock(layer, owner)?;
        let at = clock.edit_time(frame)?;
        let [mut start, mut end] = clock.guards(frame);
        for (target, name) in geometry_fields
            .map(|name| (geometry, name))
            .chain([(owner, "translate-x"), (owner, "translate-y")])
        {
            let keys = clock.scalar_keys(target, name)?;
            if let Some(prior) = keys.iter().rev().find(|key| key.time < at) {
                start = start.min(prior.time.clone());
            }
            if let Some(next) = keys.iter().find(|key| at < key.time) {
                end = end.max(next.time.clone());
            }
        }
        Ok(clock.covering_frames(&start, &end))
    }

    pub(super) fn scoped_transform_draft(
        &self,
        edit: &super::TransformPropertyValues,
        frame: u32,
        write: PoseWrite,
    ) -> Result<NcfDocuments, EditorError> {
        use nothing_format::ncf::ScalarAnimationEdit;

        let document = self
            .ncf_document(&edit.layer.occurrence)
            .expect("NCF transform layer");
        let xml = document.xml();
        let owner = node_at(&xml, &edit.layer.layers).map_err(EditorError::operation)?;
        let clock = self.ncf_clock(&edit.layer, owner)?;
        let viewport = self.ncf_viewport(document)?;
        let playhead = if matches!(write, PoseWrite::Base) {
            None
        } else {
            let at = clock.edit_time(frame)?;
            let [before, after] = clock.guards(frame);
            // A standalone scene without cuts derives its length from its
            // last key. A guard past the final sample would extend the scene.
            let terminal = crate::Project::is_ncf(&self.path)
                && !clock.shows(frame.saturating_add(1))
                && document
                    .duration()
                    .map_err(EditorError::operation)?
                    .is_none();
            Some((at, before, (!terminal).then_some(after)))
        };
        let mut draft = document.clone();
        for (&name, value) in &edit.values {
            let number = value.as_f64().expect("typed scalar");
            let (target, property) = numeric_target(owner, name, viewport)?;
            let address = if target == owner {
                edit.layer.layers.clone()
            } else {
                child_address(&edit.layer.layers, target)
            };
            let Some((at, before, after)) = &playhead else {
                draft = draft
                    .edit_attributes(&address, &[(name, &number.to_string())])
                    .map_err(EditorError::operation)?;
                continue;
            };
            let mut apply = |edit| -> Result<(), EditorError> {
                draft = draft
                    .edit_scalar_animation(&address, name, clock.project_rate(), edit)
                    .map_err(EditorError::operation)?;
                Ok(())
            };
            let keys = clock.scalar_keys(target, name)?;
            if keys.is_empty() {
                let value = number_value(target, &property).expect("validated transform scalar");
                apply(ScalarAnimationEdit::Enable {
                    at: before.clone(),
                    companion: after.as_ref().unwrap_or(at).clone(),
                    value,
                })?;
            } else if matches!(write, PoseWrite::GuardedAtPlayhead) {
                // Leave every authored neighboring pose intact. Add a guard only
                // when no original key already bounds the change on that side.
                for guard in std::iter::once(before).chain(after.iter()) {
                    let has_key = keys.iter().any(|key| {
                        if guard < at {
                            guard <= &key.time && &key.time < at
                        } else {
                            at < &key.time && &key.time <= guard
                        }
                    });
                    if !has_key {
                        let value = clock.sample_exact(target, property, guard)?;
                        apply(ScalarAnimationEdit::Set {
                            at: guard.clone(),
                            value,
                        })?;
                    }
                }
            }
            apply(ScalarAnimationEdit::Set {
                at: at.clone(),
                value: number,
            })?;
        }
        Ok(if draft.source() == document.source() {
            NcfDocuments::new()
        } else {
            NcfDocuments::from([(document.path().to_owned(), draft)])
        })
    }

    pub(super) fn set_ncf_attribute(
        &mut self,
        occurrence: &str,
        elements: &[usize],
        attribute: &str,
        value: &str,
    ) -> Result<EditResult, EditorError> {
        let document = self.ncf_document(occurrence).ok_or_else(|| {
            EditorError::new(
                "invalidTarget",
                "the occurrence does not place an NCF scene",
            )
        })?;
        let patched = document
            .edit_attributes(elements, &[(attribute, value)])
            .map_err(EditorError::operation)?;
        if patched.source() == document.source() {
            return Ok(self.result(None));
        }
        self.commit_ncf_document(patched)
    }

    fn commit_ncf_document(&mut self, patched: NcfDocument) -> Result<EditResult, EditorError> {
        let docs = NcfDocuments::from([(patched.path().to_owned(), patched)]);
        let (_, selection) = self.edit_baseline();
        self.commit_ncf_documents(&docs, selection)
    }

    pub(super) fn commit_ncf_documents(
        &mut self,
        documents: &NcfDocuments,
        selection: Bookmark,
    ) -> Result<EditResult, EditorError> {
        if documents.is_empty() {
            self.remember_selection(selection);
            return Ok(self.result(None));
        }
        let previous = Arc::clone(&self.working);
        let transition = self.install_edit(self.ncf_draft(documents.values()))?;
        self.remember(previous, selection);
        Ok(self.result(Some(transition)))
    }

    pub(super) fn ncf_draft<'a>(
        &self,
        documents: impl IntoIterator<Item = &'a NcfDocument>,
    ) -> Draft {
        let mut files = Drafts::clone(&self.working);
        files.extend(
            documents
                .into_iter()
                .map(|doc| (doc.path().to_owned(), doc.source().as_bytes().into())),
        );
        Arc::new(files)
    }
}
