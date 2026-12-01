use super::{
    EditResult, EditorError, EditorSession, LayerRef,
    properties::{LayerProperties, PropertyState},
};
use crate::{
    model::{LayerKind, ValueType},
    project::Drafts,
};
use n4_format::ncf::{NcfDocument, node_at};
use roxmltree::Node;
use serde_json::{Value, json};
use std::sync::Arc;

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

fn geometry_of<'a, 'input>(shape: Node<'a, 'input>) -> Option<Node<'a, 'input>> {
    shape.children().find(|node| {
        node.is_element()
            && matches!(
                node.tag_name().name(),
                "rect" | "ellipse" | "path" | "polygon" | "polyline" | "text" | "boolean"
            )
    })
}

fn describe(owner: Node<'_, '_>, property: &NumberProperty, group: &'static str) -> PropertyState {
    let written = owner.attribute(property.name);
    let animated = owner.children().any(|child| {
        child.has_tag_name("animate") && child.attribute("attributeName") == Some(property.name)
    });
    let value = written
        .and_then(|value| value.parse::<f64>().ok())
        .or(property.default);
    PropertyState {
        name: property.name,
        group,
        kind: ValueType::Number,
        state: if animated {
            "held"
        } else if written.is_some() {
            "written"
        } else {
            "default"
        },
        value: if animated {
            None
        } else {
            value.map(|value| json!(value))
        },
        keys: vec![],
        reason: animated.then(|| "Edit this property's NCF animation keys in the source.".into()),
        default: json!(property.default),
        range: property.range,
        unit: (group == "Geometry").then_some("px"),
        choices: &[],
        lines: false,
        canvas_editable: false,
        keyable: false,
    }
}

impl EditorSession {
    fn ncf_document(&self, occurrence: &str) -> Option<&NcfDocument> {
        let key = self
            .inspection()
            .placement(occurrence)?
            .definition
            .as_deref()?;
        self.viewer.snapshot.document.ncf_source(key)
    }

    pub(super) fn ncf_properties(
        &self,
        layer: &LayerRef,
    ) -> Option<Result<LayerProperties, EditorError>> {
        let document = self.ncf_document(&layer.occurrence)?;
        Some((|| {
            let xml = document.xml();
            let owner = node_at(&xml, &layer.layers).map_err(EditorError::operation)?;
            let mut properties = vec![describe(owner, &OPACITY, "Appearance")];
            let kind = match geometry_of(owner).map(|geometry| geometry.tag_name().name()) {
                Some("rect") => {
                    let geometry = geometry_of(owner).expect("rect geometry");
                    properties.extend(
                        RECT.iter()
                            .map(|property| describe(geometry, property, "Geometry")),
                    );
                    LayerKind::Rect
                }
                Some("text") => LayerKind::Text,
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

    pub(super) fn ncf_number_edit(
        &mut self,
        layer: &LayerRef,
        name: &str,
        wire: &Value,
    ) -> Option<Result<EditResult, EditorError>> {
        let document = self.ncf_document(&layer.occurrence)?;
        let address = (|| {
            let xml = document.xml();
            let owner = node_at(&xml, &layer.layers).map_err(EditorError::operation)?;
            let mut elements = layer.layers.clone();
            let (target, property) = if name == OPACITY.name {
                (owner, &OPACITY)
            } else {
                let property = RECT
                    .iter()
                    .find(|property| property.name == name)
                    .ok_or_else(|| {
                        EditorError::new("unknownProperty", format!("unknown NCF property {name}"))
                    })?;
                let geometry = geometry_of(owner)
                    .filter(|geometry| geometry.has_tag_name("rect"))
                    .ok_or_else(|| {
                        EditorError::new("unknownProperty", format!("this NCF layer has no {name}"))
                    })?;
                elements.push(
                    owner
                        .children()
                        .filter(Node::is_element)
                        .position(|child| child == geometry)
                        .expect("geometry child"),
                );
                (geometry, property)
            };
            if target.children().any(|child| {
                child.has_tag_name("animate")
                    && child.attribute("attributeName") == Some(property.name)
            }) {
                return Err(EditorError::new(
                    "notEditable",
                    "edit the NCF property's animation keys in the source",
                ));
            }
            let number = wire.as_f64().filter(|v| v.is_finite()).ok_or_else(|| {
                EditorError::new("invalidValue", format!("{name} takes a finite number"))
            })?;
            let previous = target
                .attribute(name)
                .and_then(|value| value.parse().ok())
                .or(property.default);
            Ok((
                elements,
                (previous != Some(number)).then(|| number.to_string()),
            ))
        })();
        Some(address.and_then(|(elements, value)| match value {
            Some(value) => self.set_ncf_attribute(&layer.occurrence, &elements, name, &value),
            None => Ok(self.result(None)),
        }))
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
        let file = document.path().to_owned();
        let mut files = Drafts::clone(&self.working);
        files.insert(file, patched.source().as_bytes().into());
        let (previous, selection) = self.edit_baseline();
        let transition = self.install_edit(Arc::new(files))?;
        self.remember(previous, selection);
        Ok(self.result(Some(transition)))
    }
}
