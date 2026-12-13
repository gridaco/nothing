//! Byte-local XML changes that leave the surrounding source intact.
use super::UnqualifiedAttributes;
#[cfg(test)]
use anyhow::{Context, ensure};
use anyhow::{Result, bail};
#[cfg(test)]
use roxmltree::Document;
use roxmltree::Node;

/// The elements that are layers. Every other child belongs to its parent layer.
#[cfg(test)]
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
pub(crate) fn escaped(value: &str, quotes: bool) -> String {
    let mut text = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => text.push_str("&amp;"),
            '<' => text.push_str("&lt;"),
            '>' if !quotes => text.push_str("&gt;"),
            '"' if quotes => text.push_str("&quot;"),
            '\'' if quotes => text.push_str("&apos;"),
            '\t' if quotes => text.push_str("&#9;"),
            '\n' if quotes => text.push_str("&#10;"),
            '\r' => text.push_str("&#13;"),
            c => text.push(c),
        }
    }
    text
}

/// Follow zero-based indexes through the authored sibling lists, as a layer
/// reference counts them.
#[cfg(test)]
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

#[cfg(test)]
pub(super) fn parse(bytes: &[u8]) -> Result<Document<'_>> {
    Ok(Document::parse(
        std::str::from_utf8(bytes).context("sequence XML must be UTF-8")?,
    )?)
}

/// One change to the text: these bytes become this text.
pub(crate) type Splice = (std::ops::Range<usize>, String);

/// The text with every splice made. The splices were read against `bytes`
/// and must not overlap. Two at one place land in the order given.
pub(crate) fn spliced(bytes: &[u8], mut splices: Vec<Splice>) -> Vec<u8> {
    // From the end of the file back, so each place is still where it was
    // read. At one place the wider goes first, so what is put in beside a
    // cut stays, and the later of two insertions goes first to land second.
    splices.reverse();
    splices.sort_by_key(|(range, _)| std::cmp::Reverse((range.start, range.end)));
    let mut output = bytes.to_vec();
    for (range, text) in splices {
        output.splice(range, text.into_bytes());
    }
    output
}

/// The white space that stands before an element, back to what precedes it.
pub(super) fn lead<'b>(bytes: &'b [u8], node: Node) -> &'b str {
    let start = node.range().start;
    let from = bytes[..start]
        .iter()
        .rposition(|byte| !byte.is_ascii_whitespace())
        .map_or(0, |at| at + 1);
    std::str::from_utf8(&bytes[from..start]).unwrap_or("")
}

/// One element cut out, with everything inside it. Where it stands alone on
/// its lines, the lines go too.
pub(super) fn cut(bytes: &[u8], node: Node) -> Splice {
    let range = node.range();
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
    (start..end, String::new())
}

/// Cut one layer out of the file, with everything inside it. Every other
/// byte stays.
#[cfg(test)]
pub(super) fn remove_layer(bytes: &[u8], layers: &[usize]) -> Result<Vec<u8>> {
    let document = parse(bytes)?;
    Ok(spliced(bytes, vec![cut(bytes, find(&document, layers)?)]))
}

/// The splices that write `values` on one element. An attribute that is
/// there has its value replaced between its quotes, or with no value goes
/// with the space before it. One that is not there is added after the last
/// attribute, in the order given.
pub(crate) fn attributes(
    bytes: &[u8],
    node: Node,
    values: &[(&str, Option<&str>)],
) -> Result<Vec<Splice>> {
    let mut edits: Vec<Splice> = Vec::new();
    let mut added = String::new();
    for &(name, value) in values {
        let written = node.unqualified_attribute_node(name);
        match (written, value) {
            (Some(attribute), Some(value)) => {
                edits.push((attribute.range_value(), escaped(value, true)))
            }
            (Some(attribute), None) => {
                let range = attribute.range();
                let from = bytes[..range.start]
                    .iter()
                    .rposition(|byte| !byte.is_ascii_whitespace())
                    .map_or(range.start, |at| at + 1);
                edits.push((from..range.end, String::new()));
            }
            (None, Some(value)) => added.push_str(&format!(" {name}=\"{}\"", escaped(value, true))),
            (None, None) => {}
        }
    }
    if !added.is_empty() {
        let end = match node.attributes().next_back() {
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
    Ok(edits)
}

/// The splice that puts new children into `parent`: after `after`, or first
/// where there is none. Each of `lines` is one line of the new children,
/// indented from its own first column. An element written in one tag opens
/// to take them.
#[cfg(test)]
pub(super) fn children(
    bytes: &[u8],
    parent: Node,
    after: Option<Node>,
    lines: &[String],
) -> Result<Splice> {
    let range = parent.range();
    let tag = parent.tag_name().name();
    let line = bytes[..range.start]
        .iter()
        .rposition(|&byte| byte == b'\n')
        .map_or(0, |at| at + 1);
    // An element that does not begin its line is indented as nothing is.
    let indent = std::str::from_utf8(&bytes[line..range.start])
        .ok()
        .filter(|before| before.chars().all(|c| c == ' ' || c == '\t'))
        .unwrap_or("");
    let mut text: String = lines
        .iter()
        .map(|line| format!("\n{indent}  {line}"))
        .collect();
    if let Some(after) = after {
        let end = after.range().end;
        return Ok((end..end, text));
    }
    let written = &bytes[range.clone()];
    if !parent.has_children() && written.ends_with(b"/>") {
        let from = written[..written.len() - 2]
            .iter()
            .rposition(|byte| !byte.is_ascii_whitespace())
            .map_or(0, |at| at + 1);
        text = format!(">{text}\n{indent}</{tag}>");
        return Ok((range.start + from..range.end, text));
    }
    let open = match parent.first_child() {
        Some(first) => first.range().start,
        None => {
            range.start
                + written
                    .windows(2)
                    .rposition(|pair| pair == b"</")
                    .with_context(|| format!("cannot find the end of <{tag}>"))?
        }
    };
    // What stood on the line of the opening tag goes to a line of its own.
    let rest = &bytes[open..range.end];
    let next = rest.iter().position(|&byte| byte == b'<').unwrap_or(0);
    if !rest[..next].contains(&b'\n') {
        if parent.has_children() {
            text.push_str(&format!("\n{indent}  "));
        } else {
            text.push_str(&format!("\n{indent}"));
        }
    }
    Ok((open..open, text))
}

/// Replace the characters inside the `child` element of one layer. The
/// element keeps its tag as written. Nothing else in the file changes.
#[cfg(test)]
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

    fn set_attributes(bytes: &[u8], layers: &[usize], values: &[(&str, &str)]) -> Result<Vec<u8>> {
        let document = parse(bytes)?;
        let node = find(&document, layers)?;
        let values: Vec<(&str, Option<&str>)> = values
            .iter()
            .map(|&(name, value)| (name, Some(value)))
            .collect();
        Ok(spliced(bytes, attributes(bytes, node, &values)?))
    }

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
        // An attribute taken away goes with the space before it.
        let document = parse(ART.as_bytes())?;
        let plate = find(&document, &[0])?;
        let gone = attributes(
            ART.as_bytes(),
            plate,
            &[("x", None), ("height", None), ("y", None)],
        )?;
        assert_eq!(
            String::from_utf8(spliced(ART.as_bytes(), gone))?,
            ART.replace(r#"  x="4""#, "").replace(r#" height="8""#, "")
        );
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

    #[test]
    fn new_children_take_lines_of_their_own_under_their_parent() -> Result<()> {
        let lines = [
            "<animate>".to_string(),
            "  <key/>".into(),
            "</animate>".into(),
        ];
        let put = |text: &str, layers: &[usize], after: bool| -> Result<String> {
            let document = parse(text.as_bytes())?;
            let parent = find(&document, layers)?;
            let after = parent.first_element_child().filter(|_| after);
            let splice = children(text.as_bytes(), parent, after, &lines)?;
            Ok(String::from_utf8(spliced(text.as_bytes(), vec![splice]))?)
        };
        // First among the children of a layer that has some.
        assert_eq!(
            put(ART, &[1], false)?,
            ART.replace(
                "  <g>\n",
                "  <g>\n    <animate>\n      <key/>\n    </animate>\n"
            )
        );
        // After a child that is there.
        assert_eq!(
            put(ART, &[0], true)?,
            ART.replace(
                "</animate>\n    <mask>",
                "</animate>\n    <animate>\n      <key/>\n    </animate>\n    <mask>"
            )
        );
        // A layer written in one tag opens.
        assert_eq!(
            put(ART, &[1, 1], false)?,
            ART.replace(
                "    <path d=\"M0 0H4\"/>\n",
                "    <path d=\"M0 0H4\">\n      <animate>\n        <key/>\n      </animate>\n    </path>\n"
            )
        );
        // What stood on the line of the opening tag moves to its own line.
        assert_eq!(
            put(ART, &[1, 0], false)?,
            ART.replace(
                "<text position=\"1 2\"><copy>",
                "<text position=\"1 2\">\n      <animate>\n        <key/>\n      </animate>\n      <copy>"
            )
        );
        assert_eq!(
            put("<sequence>\n  <rect></rect>\n</sequence>", &[0], false)?,
            "<sequence>\n  <rect>\n    <animate>\n      <key/>\n    </animate>\n  </rect>\n</sequence>"
        );
        Ok(())
    }

    #[test]
    fn splices_at_one_place_land_in_the_order_given() {
        let text = b"abcdef";
        let made = spliced(
            text,
            vec![
                (3..3, "1".into()),
                (3..5, String::new()),
                (3..3, "2".into()),
            ],
        );
        assert_eq!(made, b"abc12f");
    }
}
