//! Draw order apart from the tree.
//!
//! A scope (the scene, an inline sequence's content, or a group that composites) paints its
//! members in increasing `order`, ties in document order. Its members are its drawable
//! children, and the drawable children of every open group or warp among them, recursively.
//! An open group composites nothing of its own (no opacity, blend, mask, clip, filter or pose),
//! so a member carries only the transforms of the open groups above it.
use super::tag;
use crate::UnqualifiedAttributes;
use crate::drawable;
use roxmltree::Node;

fn is(node: Node, name: &str) -> bool {
    node.is_element() && node.tag_name().namespace().is_none() && tag(node) == name
}

fn keyed(node: Node, name: &str) -> bool {
    node.children()
        .any(|c| is(c, "animate") && c.unqualified_attribute("attributeName") == Some(name))
}

fn targeted(node: Node, name: &str) -> bool {
    node.children()
        .any(|c| is(c, "morph-target") && c.has_unqualified_attribute(name))
}

/// Whether the group or warp is a unit of its scope: it composites, so its drawables sort only
/// among themselves and the unit sorts by its own `order`. Shapes, meshes and sequences are
/// always units. The test reads the source alone, so it never changes from sample to sample.
pub fn composites(node: Node) -> bool {
    match tag(node) {
        "warp" => false,
        "group" => {
            node.has_unqualified_attribute("opacity")
                || keyed(node, "opacity")
                || targeted(node, "opacity")
                || node
                    .unqualified_attribute("blend-mode")
                    .is_some_and(|mode| mode != "pass-through")
                || keyed(node, "blend-mode")
                || node.children().any(|c| {
                    ["mask", "clip", "filter", "backdrop-filter"]
                        .iter()
                        .any(|name| is(c, name))
                })
                || crate::posed(node)
        }
        _ => true,
    }
}

/// An open group or warp: its drawables are members of the enclosing scope.
pub fn open(node: Node) -> bool {
    matches!(tag(node), "group" | "warp") && !composites(node)
}

/// Whether `order` is authored on the node, as an attribute, a track or a target.
pub fn has_order(node: Node) -> bool {
    node.has_unqualified_attribute("order") || keyed(node, "order") || targeted(node, "order")
}

/// Walk open groups iteratively, as the painter does. Only the current path is
/// needed to find members. Each member still has its ancestors in the XML tree.
pub fn members<'a, 'i>(scope: Node<'a, 'i>) -> impl Iterator<Item = Node<'a, 'i>> {
    let mut stack = vec![scope.children()];
    std::iter::from_fn(move || {
        while let Some(children) = stack.last_mut() {
            if let Some(child) = children.find(|&n| drawable(n)) {
                if open(child) {
                    stack.push(child.children());
                } else {
                    return Some(child);
                }
            } else {
                stack.pop();
            }
        }
        None
    })
}

/// Document checks: `order` belongs to units only, and not to the spatial trial.
pub fn check(node: Node) -> Result<(), String> {
    if !has_order(node) {
        return Ok(());
    }
    if node.ancestors().skip(1).any(|n| is(n, "plane")) {
        return Err("order is not part of the spatial trial".into());
    }
    if open(node) {
        return Err(format!(
            "a <{}> that composites nothing has no order; its drawables sort by their own",
            tag(node)
        ));
    }
    if let Some(raw) = node.unqualified_attribute("order")
        && !raw.parse::<f64>().is_ok_and(f64::is_finite)
    {
        return Err(format!(
            "invalid order {raw:?}; order must be a finite number"
        ));
    }
    // Check the entire track even for a hidden member. If a target and a
    // track compete, the target validator reports that conflict on the target.
    if keyed(node, "order") && !targeted(node, "order") {
        let rate = node
            .document()
            .root_element()
            .unqualified_attribute("frame-rate")
            .map(crate::rate)
            .transpose()?;
        crate::Sample::base(rate)
            .scalar(node, "order", Some(0.0))
            .map_err(|error| format!("invalid order track: {error}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use roxmltree::Document;

    #[test]
    fn open_groups_pass_their_drawables_to_the_scope() {
        let doc = Document::parse(
            r#"<scene><group id="a"><shape id="s1"/><warp><mesh id="m"/></warp></group>
              <group opacity="0.5"><shape/></group><shape id="s2"/></scene>"#,
        )
        .unwrap();
        let kinds: Vec<_> = members(doc.root_element())
            .map(|m| {
                (
                    tag(m),
                    m.ancestors().skip(1).take_while(|&n| open(n)).count(),
                )
            })
            .collect();
        assert_eq!(
            kinds,
            [("shape", 1), ("mesh", 2), ("group", 0), ("shape", 0)]
        );
    }

    #[test]
    fn deep_open_groups_do_not_use_the_call_stack() {
        let scene = format!(
            r#"<scene>{}<mesh order="1"/>{}<shape/></scene>"#,
            "<group>".repeat(16_384),
            "</group>".repeat(16_384),
        );
        let doc = Document::parse(&scene).unwrap();
        let mut members = members(doc.root_element());
        assert_eq!(tag(members.next().unwrap()), "mesh");
        assert_eq!(tag(members.next().unwrap()), "shape");
        assert!(members.next().is_none());
    }

    #[test]
    fn composing_is_read_from_the_source() {
        let doc = Document::parse(
            r#"<scene><group blend-mode="pass-through"/><group blend-mode="multiply"/>
              <group><morph-target morph="m" opacity="0"/></group>
              <group><animate attributeName="translate-x"/></group></scene>"#,
        )
        .unwrap();
        let groups: Vec<_> = doc
            .root_element()
            .children()
            .filter(|n| n.is_element())
            .map(composites)
            .collect();
        assert_eq!(groups, [false, true, true, false]);
    }
}
