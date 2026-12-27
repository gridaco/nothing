//! Which names stand in the elements of a file. An element could have dozens of
//! things and has only a few, and nobody has to search for the others in every
//! frame.
use super::{Element, is_drawable};
use nothing_format::ncf::UnqualifiedAttributes;
use roxmltree::{Document, Node};

pub(super) struct Names {
    /// Where the text of the file lies. The nodes of two files have the same
    /// numbers.
    text: usize,
    /// By the number of each node: a bit for each name that [`bit`] knows and
    /// that it has something of.
    bits: Vec<u32>,
    /// How many elements can stand in a picture.
    pub(super) drawables: usize,
}

/// What is asked of everything that stands in a scene.
#[inline(always)]
fn bit(name: &str) -> Option<u32> {
    let place = match name {
        "translate-x" => 0,
        "translate-y" => 1,
        "pivot-x" => 2,
        "pivot-y" => 3,
        "rotate" => 4,
        "skew-x" => 5,
        "scale-x" => 6,
        "scale-y" => 7,
        "opacity" => 8,
        "u" => 9,
        "v" => 10,
        "along" => 11,
        "vertex" => 12,
        "orient" => 13,
        "blend-mode" => 14,
        "mask" => 15,
        "clip" => 16,
        "filter" => 17,
        "backdrop-filter" => 18,
        "fill" => 19,
        "stroke" => 20,
        "box-shadow" => 21,
        _ => return None,
    };
    Some(1 << place)
}

impl Names {
    pub(super) fn read(document: &Document<'_>) -> Self {
        let mut names = Self {
            text: text(document),
            bits: Vec::new(),
            drawables: 0,
        };
        for node in document.descendants().filter(Node::is_element) {
            names.drawables += usize::from(is_drawable(node));
            for attribute in node.attributes() {
                names.add(node, attribute.name());
            }
            if let Some(parent) = node.parent_element() {
                let animated = (node.has_tag_name("animate"))
                    .then(|| node.unqualified_attribute("attributeName"))
                    .flatten();
                names.add(parent, animated.unwrap_or(node.tag_name().name()));
            }
        }
        names.bits.shrink_to_fit();
        names
    }

    fn add(&mut self, node: Element<'_, '_>, name: &str) {
        let Some(bit) = bit(name) else { return };
        let node = node.id().get_usize();
        if self.bits.len() <= node {
            self.bits.resize(node + 1, 0);
        }
        self.bits[node] |= bit;
    }

    /// Whether an element of this file can have an attribute with this name, an
    /// animation of it, or a child. If not, it has none.
    #[inline(always)]
    pub(super) fn can_have(&self, node: Element<'_, '_>, name: &str) -> bool {
        debug_assert_eq!(self.text, text(node.document()), "another file");
        let Some(bit) = bit(name) else { return true };
        let bits = self.bits.get(node.id().get_usize());
        bits.is_some_and(|bits| bits & bit != 0)
    }
}

fn text(document: &Document<'_>) -> usize {
    document.input_text().as_ptr().addr()
}

#[cfg(test)]
mod tests {
    use super::super::{child, place::POSE_ATTRIBUTES};
    use super::*;

    #[test]
    fn nothing_that_an_element_has_is_left_out() {
        let names = [
            "opacity",
            "u",
            "v",
            "along",
            "vertex",
            "orient",
            "blend-mode",
            "mask",
            "clip",
            "filter",
            "backdrop-filter",
            "fill",
            "stroke",
            "box-shadow",
        ];
        let pose = POSE_ATTRIBUTES.map(|(name, _)| name);
        for name in names.into_iter().chain(pose) {
            let track = format!(r#"<animate attributeName="{name}"/>"#);
            let source = format!(
                r#"<scene><group {name}="1"/><group>{track}</group><group> <{name}/> </group>
                <group><shape {name}="1"/></group><group><animate attributeName="d"/></group></scene>"#
            );
            let document = Document::parse(&source).unwrap();
            let read = Names::read(&document);
            assert_eq!(read.drawables, 6);
            let groups = document.root_element().children();
            let can_have = |node: Element<'_, '_>| read.can_have(node, name);
            let said: Vec<_> = groups.filter(Node::is_element).map(can_have).collect();
            assert_eq!(said, [true, true, true, false, false], "{name}");
            let other = names.into_iter().chain(pose).filter(|other| *other != name);
            let scene = document.root_element();
            for other in other {
                assert!(
                    scene.descendants().all(|node| !read.can_have(node, other)),
                    "{name} is no {other}"
                );
            }
        }
        // Whoever asks for something else has to look.
        let document = Document::parse("<scene/>").unwrap();
        let scene = document.root_element();
        assert!(Names::read(&document).can_have(scene, "camera"));
        assert!(child(scene, "camera").is_none());
    }
}
