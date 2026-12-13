//! NCF and SVG assign distinct meanings to attributes in different namespaces.
use roxmltree::{Attribute, Node};

/// Look up only a bare XML name. In roxmltree 0.21 a plain string also
/// matches prefixed attributes, including any that precede the bare name.
pub trait UnqualifiedAttributes<'a, 'input: 'a> {
    fn unqualified_attribute_node(&self, name: &str) -> Option<Attribute<'a, 'input>>;

    fn unqualified_attribute(&self, name: &str) -> Option<&'a str> {
        self.unqualified_attribute_node(name).map(|a| a.value())
    }

    fn has_unqualified_attribute(&self, name: &str) -> bool {
        self.unqualified_attribute_node(name).is_some()
    }
}

impl<'a, 'input: 'a> UnqualifiedAttributes<'a, 'input> for Node<'a, 'input> {
    fn unqualified_attribute_node(&self, name: &str) -> Option<Attribute<'a, 'input>> {
        self.attributes()
            .find(|a| a.name() == name && a.namespace().is_none())
    }
}
