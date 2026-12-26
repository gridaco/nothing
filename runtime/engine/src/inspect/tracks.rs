//! The hierarchy of layers behind one visual definition, read from its source.
//! It needs no GPU and no media.
use crate::{graphics::ScalarKey, render::channels::sample_scalar};
use nothing_format::ncf::UnqualifiedAttributes;
use serde::Serialize;

/// The keys of an animated property, for whoever draws them on a timeline. No
/// layer of a scene has any yet.
#[derive(Clone, Debug, Serialize)]
pub struct Track {
    pub name: String,
    /// Authored frames are local to the owning layer, even for a shared definition.
    pub keys: Vec<ScalarKey>,
}

impl Track {
    /// Value at a local frame, with a fractional offset for drawing the curve.
    pub fn sample(&self, frame: u32, fraction: f64) -> f32 {
        sample_scalar(&self.keys, frame, fraction)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Layer {
    pub name: String,
    pub kind: String,
    /// Address in the authored tree of layers.
    #[serde(rename = "authoredPath")]
    pub authored_path: Vec<usize>,
    /// Definition-relative bounds. A missing end inherits the placement end.
    pub start: u32,
    pub end: Option<u32>,
    pub tracks: Vec<Track>,
    pub children: Vec<Layer>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub info: Vec<String>,
}

// The inspection protocol owns a recursive JSON tree with a complete path
// per layer. Bound that projection before serialization or drop can exhaust
// the call stack. Editor startup needs this projection even when the client
// never requests inspection, so truncate only the affected branch.
const MAX_INSPECTION_DEPTH: usize = 256;

pub(super) fn ncf_layers<'a, 'input>(root: roxmltree::Node<'a, 'input>) -> Vec<Layer> {
    let children = |node: roxmltree::Node<'a, 'input>| {
        node.children()
            .filter(roxmltree::Node::is_element)
            .enumerate()
            .filter(|(_, child)| match child.tag_name().name() {
                "shape" | "group" | "sequence" | "plane" => true,
                "camera" => child.unqualified_attribute("projection") == Some("perspective"),
                _ => false,
            })
    };
    let mut stack = vec![(children(root), Vec::<Layer>::new())];
    let mut path = Vec::new();
    loop {
        let (siblings, layers) = stack.last_mut().unwrap();
        let Some((index, node)) = siblings.next() else {
            let (_, complete) = stack.pop().unwrap();
            let Some((_, parent)) = stack.last_mut() else {
                return complete;
            };
            parent.last_mut().unwrap().children = complete;
            path.pop();
            continue;
        };
        let kind = node.tag_name().name();
        path.push(index);
        let label = if kind == "camera" {
            node.unqualified_attribute("id").unwrap_or(kind)
        } else {
            kind
        };
        let mut layer = Layer {
            name: label.into(),
            kind: kind.into(),
            authored_path: path.clone(),
            start: 0,
            end: None,
            tracks: Vec::new(),
            children: Vec::new(),
            info: Vec::new(),
        };
        if kind == "sequence" {
            layer.info.extend(
                ["begin", "dur", "source-start", "href"]
                    .into_iter()
                    .filter_map(|attr| {
                        Some(format!("{attr} {}", node.unqualified_attribute(attr)?))
                    }),
            );
        }
        let mut nested = children(node);
        if path.len() == MAX_INSPECTION_DEPTH {
            if nested.next().is_some() {
                layer.info.push(format!(
                    "Deeper layers omitted from inspection at depth {MAX_INSPECTION_DEPTH}"
                ));
            }
            path.pop();
            layers.push(layer);
        } else {
            layers.push(layer);
            stack.push((nested, Vec::new()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Result;

    #[test]
    fn layer_projection_reports_only_omitted_children_and_preserves_siblings() -> Result<()> {
        for depth in [MAX_INSPECTION_DEPTH, MAX_INSPECTION_DEPTH + 1] {
            let source = format!(
                "<scene>{}{}<shape/></scene>",
                "<group>".repeat(depth),
                "</group>".repeat(depth)
            );
            let xml = roxmltree::Document::parse(&source)?;
            let projection = ncf_layers(xml.root_element());
            serde_json::to_writer(std::io::sink(), &projection)?;
            assert_eq!(projection[1].authored_path, [1]);
            let mut layer = &projection[0];
            for _ in 1..MAX_INSPECTION_DEPTH {
                assert!(layer.info.is_empty());
                layer = &layer.children[0];
            }
            assert!(layer.children.is_empty());
            assert_eq!(layer.info.is_empty(), depth == MAX_INSPECTION_DEPTH);
        }
        Ok(())
    }
}
