//! Where a layer is written in its artwork file, and the changes to that text
//! that leave every other byte as written. The typed reader and the edits of
//! the model are built on these.
use anyhow::{Context, Result, bail, ensure};
use roxmltree::{Document, Node};

/// The elements that are layers. Every other child belongs to its parent layer.
pub(super) const LAYERS: [&str; 11] = [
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

/// The characters an attribute or a text cannot hold as they are.
pub(super) fn escaped(value: &str, quotes: bool) -> String {
    let mut text = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => text.push_str("&amp;"),
            '<' => text.push_str("&lt;"),
            '>' if !quotes => text.push_str("&gt;"),
            '"' if quotes => text.push_str("&quot;"),
            '\'' if quotes => text.push_str("&apos;"),
            c => text.push(c),
        }
    }
    text
}

/// Follow zero-based indexes through the authored sibling lists, as a layer
/// reference counts them.
pub(super) fn find<'a, 'i>(document: &'a Document<'i>, layers: &[usize]) -> Result<Node<'a, 'i>> {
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

pub(super) fn parse(bytes: &[u8]) -> Result<Document<'_>> {
    Ok(Document::parse(
        std::str::from_utf8(bytes).context("sequence XML must be UTF-8")?,
    )?)
}

/// Cut one layer out of the file, with everything inside it. Where it stands
/// alone on its lines, the lines go too. Every other byte stays.
pub(super) fn remove_layer(bytes: &[u8], layers: &[usize]) -> Result<Vec<u8>> {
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
pub(super) fn set_attributes(
    bytes: &[u8],
    layers: &[usize],
    values: &[(&str, &str)],
) -> Result<Vec<u8>> {
    let document = parse(bytes)?;
    let node = find(&document, layers)?;
    let mut edits: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    let mut added = String::new();
    for &(name, value) in values {
        let value = escaped(value, true);
        match node.attributes().find(|attribute| attribute.name() == name) {
            Some(attribute) => edits.push((attribute.range_value(), value)),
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

/// Replace the characters inside the `child` element of one layer. The
/// element keeps its tag as written. Nothing else in the file changes.
pub(super) fn set_child_text(
    bytes: &[u8],
    layers: &[usize],
    child: &str,
    text: &str,
) -> Result<Vec<u8>> {
    let document = parse(bytes)?;
    let node = find(&document, layers)?;
    let element = node
        .children()
        .find(|part| part.is_element() && part.tag_name().name() == child)
        .with_context(|| format!("<{}> has no <{child}>", node.tag_name().name()))?;
    ensure!(
        element.children().all(|part| part.is_text()),
        "<{child}> holds more than characters"
    );
    let range = element.range();
    let written = &bytes[range.clone()];
    let text = escaped(text, false);
    let mut output = bytes.to_vec();
    if written.ends_with(b"/>") {
        // An empty element written in one tag opens to take the text.
        let open = String::from_utf8_lossy(&written[..written.len() - 2]);
        let whole = format!("{}>{text}</{child}>", open.trim_end());
        output.splice(range, whole.into_bytes());
        return Ok(output);
    }
    // `<copy>` takes no attribute, so its first `>` ends its opening tag.
    let open = written
        .iter()
        .position(|&byte| byte == b'>')
        .context("cannot find the end of the opening tag")?;
    let close = written
        .windows(2)
        .rposition(|pair| pair == b"</")
        .context("cannot find the closing tag")?;
    ensure!(open < close, "cannot find the characters of <{child}>");
    output.splice(
        range.start + open + 1..range.start + close,
        text.into_bytes(),
    );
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
        // A character the quotes cannot hold is written as an entity.
        let edited = set_attributes(ART.as_bytes(), &[0], &[("name", "a\"b <c> & 'd'")])?;
        assert_eq!(
            String::from_utf8(edited)?,
            ART.replace("'Plate'", "'a&quot;b &lt;c> &amp; &apos;d&apos;'")
        );
        Ok(())
    }

    #[test]
    fn the_characters_of_a_child_are_replaced_between_its_tags() -> Result<()> {
        let edited = set_child_text(ART.as_bytes(), &[1, 0], "copy", "C < D & E")?;
        assert_eq!(
            String::from_utf8(edited)?,
            ART.replace("A &amp; B", "C &lt; D &amp; E")
        );
        let empty = "<sequence><text><copy /></text><text><copy></copy></text></sequence>";
        let edited = set_child_text(empty.as_bytes(), &[0], "copy", "One")?;
        let edited = set_child_text(&edited, &[1], "copy", "Two")?;
        assert_eq!(
            String::from_utf8(edited)?,
            "<sequence><text><copy>One</copy></text><text><copy>Two</copy></text></sequence>"
        );
        // Spans are edited in the file.
        let spans = "<sequence><text><copy>A <span id=\"b\">B</span></copy></text></sequence>";
        assert!(set_child_text(spans.as_bytes(), &[0], "copy", "C").is_err());
        assert!(set_child_text(ART.as_bytes(), &[0], "copy", "C").is_err());
        Ok(())
    }

    #[test]
    fn a_removed_layer_takes_its_lines_and_leaves_every_other_byte() -> Result<()> {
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
