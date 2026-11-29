//! Where a layer is written in its artwork file, and an edit of its attributes
//! that leaves every other byte as written.
use anyhow::{Context, Result, bail, ensure};
use roxmltree::{Document, Node};
use std::collections::BTreeMap;

/// The elements that are layers. Every other child belongs to its parent layer.
const LAYERS: [&str; 11] = [
    "text",
    "g",
    "transform-group",
    "scene3d",
    "rect",
    "path",
    "image",
    "svg",
    "video",
    "footage",
    "backdrop",
];

/// A layer as its file states it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LayerText {
    pub tag: String,
    /// Attributes by name, as written.
    pub attributes: BTreeMap<String, String>,
    /// The `attributeName` of each `<animate>` directly under the layer.
    pub keyed: Vec<String>,
    /// The other elements directly under the layer that are not layers.
    pub parts: Vec<String>,
}

/// Follow zero-based indexes through the authored sibling lists, as a layer
/// reference counts them.
fn find<'a, 'i>(document: &'a Document<'i>, layers: &[usize]) -> Result<Node<'a, 'i>> {
    let mut node = document.root_element();
    ensure!(
        !layers.is_empty(),
        "a layer address names at least one layer"
    );
    for &index in layers {
        node = node
            .children()
            .filter(|child| child.is_element() && LAYERS.contains(&child.tag_name().name()))
            .nth(index)
            .with_context(|| format!("no layer {index} under <{}>", node.tag_name().name()))?;
    }
    Ok(node)
}

fn parse(bytes: &[u8]) -> Result<Document<'_>> {
    Ok(Document::parse(
        std::str::from_utf8(bytes).context("sequence XML must be UTF-8")?,
    )?)
}

/// Whether artwork is a shot: it states the picture beneath its layers, a
/// background or footage. Artwork without one is an overlay.
pub fn is_shot(bytes: &[u8]) -> Result<bool> {
    let root = parse(bytes)?;
    let root = root.root_element();
    Ok(root.has_attribute("background") || root.has_attribute("source"))
}

pub fn layer(bytes: &[u8], layers: &[usize]) -> Result<LayerText> {
    let document = parse(bytes)?;
    let node = find(&document, layers)?;
    let mut text = LayerText {
        tag: node.tag_name().name().to_owned(),
        attributes: node
            .attributes()
            .map(|attribute| (attribute.name().to_owned(), attribute.value().to_owned()))
            .collect(),
        ..LayerText::default()
    };
    for child in node.children().filter(Node::is_element) {
        match child.tag_name().name() {
            "animate" => text
                .keyed
                .extend(child.attribute("attributeName").map(str::to_owned)),
            name if LAYERS.contains(&name) => {}
            name => text.parts.push(name.to_owned()),
        }
    }
    Ok(text)
}

/// How many layers lie directly under the root.
pub fn layer_count(bytes: &[u8]) -> Result<usize> {
    let document = parse(bytes)?;
    Ok(document
        .root_element()
        .children()
        .filter(|child| child.is_element() && LAYERS.contains(&child.tag_name().name()))
        .count())
}

/// Cut one layer out of the file, with everything inside it. Where it stands
/// alone on its lines, the lines go too. Every other byte stays.
pub fn remove_layer(bytes: &[u8], layers: &[usize]) -> Result<Vec<u8>> {
    let document = parse(bytes)?;
    let range = find(&document, layers)?.range();
    let (mut start, mut end) = (range.start, range.end);
    let line = bytes[..start]
        .iter()
        .rposition(|&byte| byte == b'\n')
        .map_or(0, |at| at + 1);
    let next = bytes[end..]
        .iter()
        .position(|&byte| byte == b'\n')
        .map_or(bytes.len(), |at| end + at + 1);
    let blank = |part: &[u8]| part.iter().all(u8::is_ascii_whitespace);
    if blank(&bytes[line..start]) && blank(&bytes[end..next]) {
        (start, end) = (line, next);
    }
    let mut output = bytes.to_vec();
    output.drain(start..end);
    Ok(output)
}

/// Write `values` on one layer. An attribute that is there has its value
/// replaced between its quotes. One that is not is added after the last
/// attribute, in the order given. Nothing else in the file changes.
pub fn set_attributes(bytes: &[u8], layers: &[usize], values: &[(&str, &str)]) -> Result<Vec<u8>> {
    let document = parse(bytes)?;
    let node = find(&document, layers)?;
    let mut edits: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    let mut added = String::new();
    for &(name, value) in values {
        ensure!(
            !value.contains(['"', '\'', '<', '&']),
            "{name}={value:?} cannot be written as an attribute"
        );
        match node.attributes().find(|attribute| attribute.name() == name) {
            Some(attribute) => edits.push((attribute.range_value(), value.to_owned())),
            None => added.push_str(&format!(" {name}=\"{value}\"")),
        }
    }
    if !added.is_empty() {
        let end = match node.attributes().last() {
            Some(last) => last.range().end,
            None => {
                let name = node.tag_name().name();
                let start = node.range().start + 1;
                if bytes.get(start..start + name.len()) != Some(name.as_bytes()) {
                    bail!("cannot find the end of <{name}>");
                }
                start + name.len()
            }
        };
        edits.push((end..end, added));
    }
    // From the end of the file back, so each place is still where it was read.
    edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    let mut output = bytes.to_vec();
    for (range, text) in edits {
        output.splice(range, text.into_bytes());
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ART: &str = r##"<sequence background="#102030">
  <!-- The plate. -->
  <camera id="wide"/>
  <rect name='Plate'  x="4"   position = "10 20" width="8" height="8">
    <animate attributeName="opacity"><key frame="0" value="1"/></animate>
    <mask><rect width="4" height="4"/></mask>
  </rect>
  <g>
    <text position="1 2"><copy>A &amp; B</copy></text>
    <path d="M0 0H4"/>
  </g>
</sequence>
"##;

    #[test]
    fn a_layer_is_found_by_the_indexes_of_a_layer_reference() -> Result<()> {
        let plate = layer(ART.as_bytes(), &[0])?;
        assert_eq!(plate.tag, "rect");
        assert_eq!(plate.attributes["position"], "10 20");
        assert_eq!(plate.keyed, ["opacity"]);
        // The rectangle inside the mask belongs to the mask and is no layer here.
        assert_eq!(plate.parts, ["mask"]);
        assert_eq!(layer(ART.as_bytes(), &[1, 0])?.tag, "text");
        assert_eq!(layer(ART.as_bytes(), &[1, 1])?.tag, "path");
        assert!(layer(ART.as_bytes(), &[2]).is_err());
        assert!(layer(ART.as_bytes(), &[0, 0]).is_err());
        Ok(())
    }

    #[test]
    fn an_edit_changes_the_values_it_names_and_no_other_byte() -> Result<()> {
        let edited = set_attributes(
            ART.as_bytes(),
            &[0],
            &[
                ("position", "12.5 -3"),
                ("rotation", "30"),
                ("scale", "2 1"),
            ],
        )?;
        let expected = ART.replace(
            r#"position = "10 20" width="8" height="8">"#,
            r#"position = "12.5 -3" width="8" height="8" rotation="30" scale="2 1">"#,
        );
        assert_eq!(String::from_utf8(edited)?, expected);
        // A layer with no attribute takes its first after the tag name.
        let edited = set_attributes(ART.as_bytes(), &[1], &[("rotation", "-90")])?;
        assert_eq!(
            String::from_utf8(edited)?,
            ART.replace("<g>", r#"<g rotation="-90">"#)
        );
        // An attribute in single quotes keeps them.
        let edited = set_attributes(ART.as_bytes(), &[0], &[("name", "Card")])?;
        assert_eq!(String::from_utf8(edited)?, ART.replace("'Plate'", "'Card'"));
        assert!(set_attributes(ART.as_bytes(), &[0], &[("name", "a\"b")]).is_err());
        Ok(())
    }

    #[test]
    fn a_removed_layer_takes_its_lines_and_leaves_every_other_byte() -> Result<()> {
        assert_eq!(layer_count(ART.as_bytes())?, 2);
        // The plate goes with its keys and its mask. The comment above it stays.
        let edited = String::from_utf8(remove_layer(ART.as_bytes(), &[0])?)?;
        let from = ART.find("  <rect name='Plate'").unwrap();
        let to = ART.find("  <g>").unwrap();
        assert_eq!(edited, format!("{}{}", &ART[..from], &ART[to..]));
        // A child of a group leaves the group and its sibling.
        let edited = String::from_utf8(remove_layer(ART.as_bytes(), &[1, 0])?)?;
        assert_eq!(
            edited,
            ART.replace(
                "    <text position=\"1 2\"><copy>A &amp; B</copy></text>\n",
                ""
            )
        );
        // Beside something else on its line, only the element goes.
        let inline = "<sequence><rect width=\"1\"/><g/> </sequence>";
        let edited = String::from_utf8(remove_layer(inline.as_bytes(), &[0])?)?;
        assert_eq!(edited, "<sequence><g/> </sequence>");
        assert!(remove_layer(ART.as_bytes(), &[2]).is_err());
        Ok(())
    }
}
