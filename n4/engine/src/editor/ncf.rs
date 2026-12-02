mod animation;
use super::{
    Bookmark, Draft, EditResult, EditorError, EditorSession, LayerRef,
    properties::{LayerProperties, PropertyState},
};
use crate::{
    model::{LayerKind, ValueType},
    project::Drafts,
    render::ncf::POSE_ATTRIBUTES,
};
use n4_format::ncf::{NcfDocument, node_at};
use roxmltree::Node;
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

pub(super) type NcfDocuments = BTreeMap<PathBuf, NcfDocument>;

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

const RECT: &[NumberProperty] = &[
    NumberProperty {
        name: "x",
        default: Some(0.),
        range: None,
    },
    NumberProperty {
        name: "y",
        default: Some(0.),
        range: None,
    },
    NumberProperty {
        name: "width",
        default: None,
        range: None,
    },
    NumberProperty {
        name: "height",
        default: None,
        range: None,
    },
];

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
        "camera" if owner.attribute("projection") == Some("perspective") => &[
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
        child.has_tag_name("animate") && child.attribute("attributeName") == Some(name)
    })
}

fn number_value(owner: Node<'_, '_>, property: &NumberProperty) -> Option<f64> {
    owner
        .attribute(property.name)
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
        (_, "Geometry", _) | (_, _, "translate-x" | "translate-y" | "pivot-x" | "pivot-y") => {
            Some("px")
        }
        _ => None,
    };
    let tracks = animation::track_count(owner, property.name);
    let (state, value, keys, outgoing_key_frame, reason) = match tracks {
        0 => (
            if owner.has_attribute(property.name) {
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
    } else if let Some(property) = pose_properties().find(|property| property.name == name) {
        Ok((owner, property))
    } else if let Some(property) = RECT.iter().copied().find(|property| property.name == name)
        && let Some(geometry) = geometry_of(owner).filter(|geometry| geometry.has_tag_name("rect"))
    {
        Ok((geometry, property))
    } else {
        Err(unknown_property(name))
    }
}

fn unknown_property(name: &str) -> EditorError {
    EditorError::new("unknownProperty", format!("this NCF layer has no {name}"))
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
                    n4_format::ncf::ScalarAnimationEdit::Set { at, value: number },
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
            let kind = match geometry_of(owner) {
                Some(geometry) if geometry.has_tag_name("rect") => {
                    for property in RECT {
                        properties.push(describe(geometry, property, "Geometry", &clock, frame)?);
                    }
                    LayerKind::Rect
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
