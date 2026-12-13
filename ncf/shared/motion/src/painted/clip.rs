//! Clip sources are sampled on the owner's timeline.
use super::{Result, tag};
use crate::{UnqualifiedAttributes, timeline};
use roxmltree::Node;

/// The meshes a clip names.
pub fn names<'a>(clip: Node<'a, '_>) -> impl Iterator<Item = &'a str> {
    clip.unqualified_attribute("by")
        .unwrap_or("")
        .split_ascii_whitespace()
}

fn position(node: Node) -> String {
    let at = node.document().text_pos_at(node.range().start);
    format!("{}:{}", at.row, at.col)
}

/// The mesh with this ID, or why there is none.
pub fn source<'a, 'i>(clip: Node<'a, 'i>, id: &str) -> Result<Node<'a, 'i>> {
    let Some(found) = clip.document().descendants().find(|n| {
        n.is_element()
            && n.tag_name().namespace().is_none()
            && matches!(tag(*n), "group" | "camera" | "morph" | "mesh")
            && n.unqualified_attribute("id") == Some(id)
    }) else {
        return Err(format!("no mesh has id \"{id}\""));
    };
    if !found.has_tag_name("mesh") {
        return Err(format!("\"{id}\" names a <{}>, not a <mesh>", tag(found)));
    }
    Ok(found)
}

/// Document checks of one `clip`.
pub fn check(clip: Node) -> Result<()> {
    let owner = clip.parent_element().expect("a clip has an owner");
    if clip.ancestors().any(|n| n.has_tag_name("mask")) {
        return Err("a clip cannot be inside a <mask>".into());
    }
    if !clip.has_unqualified_attribute("by") {
        return Err("missing required attribute by".into());
    }
    if names(clip).next().is_none() {
        return Err("a clip names at least one mesh".into());
    }
    let mut seen: Vec<&str> = Vec::new();
    for id in names(clip) {
        if seen.contains(&id) {
            return Err(format!("mesh \"{id}\" is named twice"));
        }
        seen.push(id);
        let mesh = source(clip, id)?;
        if mesh == owner {
            return Err(format!("mesh \"{id}\" cannot clip itself"));
        }
        if mesh.ancestors().any(|n| n.has_tag_name("mask")) {
            return Err(format!(
                "mesh \"{id}\" is declared at {} inside a <mask>",
                position(mesh)
            ));
        }
        if timeline(mesh) != timeline(clip) {
            return Err(format!(
                "mesh \"{id}\" is declared at {}, across a sequence boundary",
                position(mesh)
            ));
        }
    }
    if let Some(value) = clip.unqualified_attribute("invert")
        && !matches!(value, "true" | "false")
    {
        return Err(format!("invalid invert={value:?}"));
    }
    Ok(())
}
