//! Artwork XML read into the model and changed by the model's edits.
//!
//! This is where the model meets the text: which element is which kind of
//! layer, which attribute holds which property, how a value is written, and
//! which defaults a file leaves out. Nothing outside this module spells any
//! of it. A new format replaces these three functions and keeps their shape.
// TODO(format): Read the painter's layers through this reader too. Today the
// painter is fed by the older reader beside it, and a test holds the two to
// the same values.
use super::site;
use crate::model::{
    Address, Authored, Colour, Edit, LayerKind, NewArtwork, Node, Property, PropertyId, Stated,
    TABLE, Value, ValueType, property,
};
use anyhow::{Result, bail, ensure};
use roxmltree::Node as Element;

/// The deepest a layer may sit. The painter's reader stops at the same depth.
const DEPTH: usize = 128;

fn kind_of(tag: &str) -> Option<LayerKind> {
    Some(match tag {
        "text" => LayerKind::Text,
        "g" => LayerKind::Group,
        "transform-group" => LayerKind::TransformGroup,
        "scene3d" => LayerKind::Scene,
        "rect" => LayerKind::Rect,
        "path" => LayerKind::Path,
        "image" => LayerKind::Image,
        "svg" => LayerKind::Svg,
        "video" => LayerKind::Video,
        "footage" => LayerKind::Footage,
        "backdrop" => LayerKind::Backdrop,
        _ => return None,
    })
}

/// The attribute that holds a property. A copy is the characters of a child.
fn attribute(id: PropertyId) -> Option<&'static str> {
    Some(match id {
        PropertyId::Name => "name",
        PropertyId::Position => "position",
        PropertyId::Pivot => "pivot",
        PropertyId::Rotation => "rotation",
        PropertyId::Skew => "skew",
        PropertyId::Scale => "scale",
        PropertyId::Blend => "blend",
        PropertyId::Fill => "fill",
        PropertyId::Copy => return None,
    })
}

/// The `<animate>` names that put keys on a property, and whether grouped
/// pose keys do.
fn keyed_by(id: PropertyId) -> (&'static [&'static str], bool) {
    match id {
        PropertyId::Position => (&["translate-x", "translate-y"], true),
        PropertyId::Rotation => (&["rotation"], false),
        PropertyId::Scale => (&["scale", "scale-x", "scale-y"], true),
        _ => (&[], false),
    }
}

/// A number as a file states it: no more than four decimals, none it does not
/// need, and no negative zero.
fn number_text(value: f64) -> String {
    let text = format!("{:.4}", value + 0.);
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".into()
    } else {
        text.into()
    }
}

fn numbers(text: &str) -> Option<Vec<f64>> {
    text.split_ascii_whitespace()
        .map(|part| part.parse().ok().filter(|value: &f64| value.is_finite()))
        .collect()
}

/// Read what an attribute says as a value of the property, or say why not.
fn value_of(property: &Property, kind: LayerKind, text: &str) -> Result<Value, String> {
    let unread = || format!("cannot read {}={text:?}", property.name);
    match property.kind {
        ValueType::Number => match numbers(text).as_deref() {
            Some([number]) => Ok(Value::Number(*number)),
            _ => Err(unread()),
        },
        ValueType::Pair => match numbers(text).as_deref() {
            Some([x, y]) => Ok(Value::Pair([*x, *y])),
            // One factor scales both axes alike.
            Some([both]) if property.id == PropertyId::Scale => Ok(Value::Pair([*both; 2])),
            _ => Err(unread()),
        },
        ValueType::Colour => {
            if text == "none" && kind != LayerKind::Text {
                return Err("the layer has no fill".into());
            }
            Colour::from_hex(text)
                // A text is drawn in an opaque colour.
                .filter(|colour| kind != LayerKind::Text || text.len() == 7 && colour.alpha == 255)
                .map(Value::Colour)
                .ok_or_else(unread)
        }
        ValueType::Choice => {
            if property.choices.contains(&text) {
                Ok(Value::Choice(text.into()))
            } else {
                Err(unread())
            }
        }
        ValueType::Text => Ok(Value::Text(text.into())),
    }
}

/// The copy of a text, where it is plain characters.
fn copy_of(element: Element) -> Stated {
    let Some(copy) = part(element, "copy") else {
        return Stated::Held("the text has no copy".into());
    };
    if copy.children().any(|child| child.is_element()) {
        return Stated::Held("the copy has named spans, which are edited in its file".into());
    }
    if !copy.children().all(|child| child.is_text()) {
        return Stated::Held("the copy holds more than characters".into());
    }
    let text = copy.children().filter_map(|child| child.text()).collect();
    Stated::Written(Value::Text(text))
}

fn part<'a, 'i>(element: Element<'a, 'i>, tag: &str) -> Option<Element<'a, 'i>> {
    element
        .children()
        .find(|child| child.is_element() && child.tag_name().name() == tag)
}

fn stated(element: Element, kind: LayerKind, property: &Property) -> Stated {
    let (names, poses) = keyed_by(property.id);
    let animated = element.children().any(|child| {
        child.is_element()
            && child.tag_name().name() == "animate"
            && child
                .attribute("attributeName")
                .is_some_and(|name| names.contains(&name))
    });
    if animated || poses && part(element, "motion").is_some() {
        return Stated::Keyed;
    }
    if property.id == PropertyId::Position && part(element, "text-anchor").is_some() {
        return Stated::Held("the layer follows a point of a text".into());
    }
    let Some(name) = attribute(property.id) else {
        return copy_of(element);
    };
    match element.attribute(name) {
        None => Stated::Default(property.default.value()),
        Some(text) => match value_of(property, kind, text) {
            Ok(value) => Stated::Written(value),
            Err(reason) => Stated::Held(reason),
        },
    }
}

fn layers(parent: Element, depth: usize) -> Vec<Node> {
    if depth >= DEPTH {
        return Vec::new();
    }
    parent
        .children()
        .filter(|child| child.is_element())
        .filter_map(|child| Some((child, kind_of(child.tag_name().name())?)))
        .map(|(child, kind)| Node {
            kind,
            values: TABLE
                .iter()
                .filter(|property| property.applies_to(kind))
                .map(|property| (property.id, stated(child, kind, property)))
                .collect(),
            children: layers(child, depth + 1),
        })
        .collect()
}

/// Read an artwork file as the model sees it. A value this reader cannot make
/// out is held with the reason, and the rest of the file still reads.
pub fn read(bytes: &[u8]) -> Result<Authored> {
    let document = site::parse(bytes)?;
    let root = document.root_element();
    ensure!(
        root.tag_name().name() == "sequence",
        "expected <sequence>, found <{}>",
        root.tag_name().name()
    );
    Ok(Authored {
        ground: root.has_attribute("background") || root.has_attribute("source"),
        layers: layers(root, 0),
    })
}

/// A value as this format writes it.
fn written(property: &Property, kind: LayerKind, value: &Value) -> Result<String> {
    Ok(match value {
        Value::Number(number) => number_text(*number),
        Value::Pair(pair) => {
            let [x, y] = pair.map(number_text);
            if property.id == PropertyId::Scale && x == y {
                x
            } else {
                format!("{x} {y}")
            }
        }
        Value::Colour(colour) => {
            ensure!(
                kind != LayerKind::Text || colour.alpha == 255,
                "a text is drawn in an opaque colour"
            );
            colour.hex()
        }
        Value::Text(text) | Value::Choice(text) => text.clone(),
    })
}

/// Set properties of one layer, in the order given.
fn set(bytes: &[u8], address: &Address, edits: &[(PropertyId, &Value)]) -> Result<Vec<u8>> {
    let document = site::parse(bytes)?;
    let element = site::find(&document, address.indexes())?;
    let kind = kind_of(element.tag_name().name()).expect("an address finds a layer");
    let mut attributes: Vec<(&str, String)> = Vec::new();
    let mut copy = None;
    for &(id, value) in edits {
        let property = property(id);
        let name = property.name;
        ensure!(
            property.applies_to(kind),
            "<{}> has no {name}",
            element.tag_name().name()
        );
        if let Err(reason) = property.check(value) {
            bail!(reason);
        }
        match stated(element, kind, property) {
            Stated::Keyed => bail!("{name} is keyed, and keys cannot be edited here yet"),
            Stated::Held(reason) if attribute(id).is_none() => bail!(reason),
            _ => {}
        }
        match (attribute(id), value) {
            (Some(attribute), value) => {
                attributes.push((attribute, written(property, kind, value)?))
            }
            (None, Value::Text(text)) => copy = Some(text.as_str()),
            (None, _) => bail!("{name} is a text"),
        }
    }
    let pairs: Vec<(&str, &str)> = attributes
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    let mut output = if pairs.is_empty() {
        bytes.to_vec()
    } else {
        site::set_attributes(bytes, address.indexes(), &pairs)?
    };
    if let Some(text) = copy {
        output = site::set_child_text(&output, address.indexes(), "copy", text)?;
    }
    Ok(output)
}

/// Apply `edits` to an artwork file in the order given. Only the bytes an
/// edit names change. An address is read against the text as the edits
/// before it left it.
pub fn apply(bytes: &[u8], edits: &[Edit]) -> Result<Vec<u8>> {
    let mut text = bytes.to_vec();
    let mut at = 0;
    while at < edits.len() {
        match &edits[at] {
            Edit::Remove { node } => {
                text = site::remove_layer(&text, node.indexes())?;
                at += 1;
            }
            Edit::Set { node, .. } => {
                // Every value set on the same layer next is written in one pass.
                let run: Vec<(PropertyId, &Value)> = edits[at..]
                    .iter()
                    .map_while(|edit| match edit {
                        Edit::Set {
                            node: same,
                            property,
                            value,
                        } if same == node => Some((*property, value)),
                        _ => None,
                    })
                    .collect();
                text = set(&text, node, &run)?;
                at += run.len();
            }
        }
    }
    Ok(text)
}

/// The text of a new artwork file that holds one picture.
pub fn create(new: &NewArtwork) -> Vec<u8> {
    let ground = new
        .ground
        .map(|colour| format!(" background=\"{}\"", colour.hex()))
        .unwrap_or_default();
    let (tag, timing) = match new.movie {
        Some((frames, [width, height])) => (
            "video",
            format!(" start=\"0\" source-in=\"0\" duration=\"{frames}\" size=\"{width} {height}\""),
        ),
        None => ("image", String::new()),
    };
    // A layer at the origin states no position.
    let [x, y] = new.position.map(number_text);
    let position = if x == "0" && y == "0" {
        String::new()
    } else {
        format!(" position=\"{x} {y}\"")
    };
    let quoted = |value: &str| {
        value
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('"', "&quot;")
    };
    format!(
        "<sequence{ground}>\n  <{tag} name=\"{}\" source=\"{}\"{timing}{position}/>\n</sequence>\n",
        quoted(&new.name),
        quoted(&new.source),
    )
    .into_bytes()
}

/// Artwork of grey squares, sixteen across, for an overlay to be seen over.
pub fn checkerboard([width, height]: [u32; 2]) -> Vec<u8> {
    const DARK: &str = "#4a4a4a";
    const LIGHT: &str = "#6a6a6a";
    let cell = width.div_ceil(16).max(1);
    let mut text = format!("<sequence background=\"{DARK}\">\n");
    for row in 0..height.div_ceil(cell) {
        for column in (row % 2..width.div_ceil(cell)).step_by(2) {
            text += &format!(
                "  <rect position=\"{} {}\" width=\"{cell}\" height=\"{cell}\" fill=\"{LIGHT}\"/>\n",
                column * cell,
                row * cell
            );
        }
    }
    (text + "</sequence>\n").into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value as Json;

    const ART: &str = r##"<sequence background="#102030">
  <!-- The plate. -->
  <camera id="wide"/>
  <rect name='Plate'  x="4"   position = "10 20" width="8" height="8" fill="#ffba64">
    <animate attributeName="rotation"><key frame="0" value="0"/></animate>
    <mask><rect width="4" height="4"/></mask>
  </rect>
  <g scale="2" blend="multiply">
    <text position="1 2" fill="#ffffff"><copy>A &amp; B</copy></text>
    <path d="M0 0H4"/>
  </g>
</sequence>
"##;

    fn place(indexes: &[usize]) -> Address {
        Address::place(indexes)
    }

    fn set_one(
        text: &str,
        indexes: &[usize],
        property: PropertyId,
        value: Value,
    ) -> Result<String> {
        let edit = Edit::Set {
            node: place(indexes),
            property,
            value,
        };
        Ok(String::from_utf8(apply(text.as_bytes(), &[edit])?)?)
    }

    #[test]
    fn a_file_reads_as_layers_of_a_kind_with_each_property_stated() -> Result<()> {
        let art = read(ART.as_bytes())?;
        assert!(art.ground);
        assert_eq!(art.layers.len(), 2);
        let plate = art.node(&place(&[0])).unwrap();
        assert_eq!(plate.kind, LayerKind::Rect);
        // The rectangle inside the mask belongs to the mask and is no layer here.
        assert!(plate.children.is_empty());
        let written = |value| Some(&Stated::Written(value)).cloned();
        assert_eq!(
            plate.stated(PropertyId::Name).cloned(),
            written(Value::Text("Plate".into()))
        );
        assert_eq!(
            plate.stated(PropertyId::Position).cloned(),
            written(Value::Pair([10., 20.]))
        );
        assert_eq!(plate.stated(PropertyId::Rotation), Some(&Stated::Keyed));
        assert_eq!(
            plate.stated(PropertyId::Scale),
            Some(&Stated::Default(Value::Pair([1.; 2])))
        );
        assert_eq!(
            plate.stated(PropertyId::Fill).cloned(),
            written(Value::Colour(Colour::from_hex("#ffba64").unwrap()))
        );
        // A rectangle has no copy.
        assert_eq!(plate.stated(PropertyId::Copy), None);
        let group = art.node(&place(&[1])).unwrap();
        assert_eq!(group.kind, LayerKind::Group);
        assert_eq!(
            group.stated(PropertyId::Scale).cloned(),
            written(Value::Pair([2.; 2]))
        );
        assert_eq!(
            group.stated(PropertyId::Blend).cloned(),
            written(Value::Choice("multiply".into()))
        );
        let text = art.node(&place(&[1, 0])).unwrap();
        assert_eq!(
            text.stated(PropertyId::Copy).cloned(),
            written(Value::Text("A & B".into()))
        );
        assert_eq!(art.node(&place(&[1, 1])).unwrap().kind, LayerKind::Path);
        assert_eq!(art.node(&place(&[2])), None);
        assert_eq!(art.node(&place(&[0, 0])), None);
        assert_eq!(art.node(&place(&[])), None);
        Ok(())
    }

    #[test]
    fn a_value_that_cannot_be_read_is_held_and_the_rest_still_reads() -> Result<()> {
        let art = read(
            br##"<sequence>
  <rect position="ten 20" rotation="30" fill="none" blend="screen"/>
  <text fill="#ffffff80" scale="1 2 3"><copy>A <span id="b">B</span></copy></text>
  <image source="a.png"><text-anchor target="t"/></image>
  <rect><motion><key frame="0" x="0" y="0"/></motion></rect>
</sequence>"##,
        )?;
        assert!(!art.ground);
        let held = |node: &Node, id| match node.stated(id) {
            Some(Stated::Held(reason)) => reason.clone(),
            other => panic!("{id:?} is {other:?}"),
        };
        let rect = &art.layers[0];
        assert_eq!(
            held(rect, PropertyId::Position),
            r#"cannot read position="ten 20""#
        );
        assert_eq!(held(rect, PropertyId::Fill), "the layer has no fill");
        assert_eq!(
            held(rect, PropertyId::Blend),
            r#"cannot read blend="screen""#
        );
        assert_eq!(
            rect.stated(PropertyId::Rotation),
            Some(&Stated::Written(Value::Number(30.)))
        );
        let text = &art.layers[1];
        assert_eq!(
            held(text, PropertyId::Fill),
            r##"cannot read fill="#ffffff80""##
        );
        assert_eq!(
            held(text, PropertyId::Scale),
            r#"cannot read scale="1 2 3""#
        );
        assert!(held(text, PropertyId::Copy).contains("named spans"));
        assert_eq!(
            held(&art.layers[2], PropertyId::Position),
            "the layer follows a point of a text"
        );
        // Grouped pose keys move and scale a layer, and leave its turn alone.
        let posed = &art.layers[3];
        assert_eq!(posed.stated(PropertyId::Position), Some(&Stated::Keyed));
        assert_eq!(posed.stated(PropertyId::Scale), Some(&Stated::Keyed));
        assert_eq!(
            posed.stated(PropertyId::Rotation),
            Some(&Stated::Default(Value::Number(0.)))
        );
        assert!(read(b"<svg/>").is_err());
        Ok(())
    }

    #[test]
    fn an_edit_changes_the_value_it_names_and_no_other_byte() -> Result<()> {
        let edits = [
            Edit::Set {
                node: place(&[0]),
                property: PropertyId::Position,
                value: Value::Pair([12.5, -3.]),
            },
            Edit::Set {
                node: place(&[0]),
                property: PropertyId::Skew,
                value: Value::Number(30.),
            },
            Edit::Set {
                node: place(&[0]),
                property: PropertyId::Scale,
                value: Value::Pair([2., 1.]),
            },
        ];
        let edited = String::from_utf8(apply(ART.as_bytes(), &edits)?)?;
        assert_eq!(
            edited,
            ART.replace(
                r##"position = "10 20" width="8" height="8" fill="#ffba64">"##,
                r##"position = "12.5 -3" width="8" height="8" fill="#ffba64" skew="30" scale="2 1">"##,
            )
        );
        // A scale alike on both axes is one factor, and a number has the
        // decimals it needs.
        assert_eq!(
            set_one(
                ART,
                &[1],
                PropertyId::Scale,
                Value::Pair([0.33333, 0.33333])
            )?,
            ART.replace(r#"scale="2""#, r#"scale="0.3333""#)
        );
        assert_eq!(
            set_one(ART, &[1], PropertyId::Rotation, Value::Number(-0.00001))?,
            ART.replace(r#"blend="multiply""#, r#"blend="multiply" rotation="0""#)
        );
        assert_eq!(
            set_one(ART, &[0], PropertyId::Name, Value::Text("Card".into()))?,
            ART.replace("'Plate'", "'Card'")
        );
        assert_eq!(
            set_one(
                ART,
                &[0],
                PropertyId::Fill,
                Value::Colour(Colour::from_hex("#00000080").unwrap())
            )?,
            ART.replace("#ffba64", "#00000080")
        );
        assert_eq!(
            set_one(
                ART,
                &[1],
                PropertyId::Blend,
                Value::Choice("destination-out".into())
            )?,
            ART.replace("multiply", "destination-out")
        );
        assert_eq!(
            set_one(ART, &[1, 0], PropertyId::Copy, Value::Text("C < D".into()))?,
            ART.replace("A &amp; B", "C &lt; D")
        );
        Ok(())
    }

    #[test]
    fn an_edit_the_layer_cannot_take_is_refused() {
        let refused = |indexes: &[usize], property, value| {
            set_one(ART, indexes, property, value)
                .unwrap_err()
                .to_string()
        };
        // Keys cannot be edited yet, and a constant beside them would be a second definition.
        assert!(refused(&[0], PropertyId::Rotation, Value::Number(10.)).contains("keyed"));
        assert!(refused(&[0], PropertyId::Copy, Value::Text("A".into())).contains("no copy"));
        assert!(refused(&[0], PropertyId::Scale, Value::Pair([0., 1.])).contains("zero"));
        assert!(refused(&[0], PropertyId::Position, Value::Number(1.)).contains("two numbers"));
        assert!(
            refused(&[1], PropertyId::Blend, Value::Choice("screen".into())).contains("one of")
        );
        let alpha = Value::Colour(Colour::from_hex("#00000080").unwrap());
        assert!(refused(&[1, 0], PropertyId::Fill, alpha).contains("opaque"));
        assert!(refused(&[4], PropertyId::Rotation, Value::Number(10.)).contains("no layer"));
    }

    #[test]
    fn a_removed_layer_leaves_the_addresses_before_it() -> Result<()> {
        let edits = [
            Edit::Remove {
                node: place(&[1, 1]),
            },
            Edit::Set {
                node: place(&[1, 0]),
                property: PropertyId::Rotation,
                value: Value::Number(5.),
            },
            Edit::Remove { node: place(&[0]) },
        ];
        let art = read(&apply(ART.as_bytes(), &edits)?)?;
        assert_eq!(art.layers.len(), 1);
        assert_eq!(art.layers[0].children.len(), 1);
        assert_eq!(
            art.node(&place(&[0, 0]))
                .unwrap()
                .stated(PropertyId::Rotation),
            Some(&Stated::Written(Value::Number(5.)))
        );
        Ok(())
    }

    #[test]
    fn a_new_file_holds_one_picture_and_reads_back() -> Result<()> {
        let image = create(&NewArtwork {
            ground: None,
            name: "A \"card\" & more".into(),
            source: "assets/card.png".into(),
            position: [0., 0.],
            movie: None,
        });
        assert_eq!(
            String::from_utf8(image.clone())?,
            "<sequence>\n  <image name=\"A &quot;card&quot; &amp; more\" source=\"assets/card.png\"/>\n</sequence>\n"
        );
        let art = read(&image)?;
        assert!(!art.ground);
        assert_eq!(
            art.layers[0].stated(PropertyId::Name),
            Some(&Stated::Written(Value::Text("A \"card\" & more".into())))
        );
        let movie = create(&NewArtwork {
            ground: Some(Colour {
                rgb: [0; 3],
                alpha: 255,
            }),
            name: "clip".into(),
            source: "assets/clip.mp4".into(),
            position: [12.5, -4.],
            movie: Some((48, [640, 360])),
        });
        assert_eq!(
            String::from_utf8(movie.clone())?,
            "<sequence background=\"#000000\">\n  <video name=\"clip\" source=\"assets/clip.mp4\" start=\"0\" source-in=\"0\" duration=\"48\" size=\"640 360\" position=\"12.5 -4\"/>\n</sequence>\n"
        );
        let art = read(&movie)?;
        assert!(art.ground);
        assert_eq!(art.layers[0].kind, LayerKind::Video);
        Ok(())
    }

    /// The name in the model is the name in the file, for every property an
    /// attribute holds. A format that spells one otherwise changes this test.
    #[test]
    fn an_attribute_has_the_name_of_its_property() {
        for property in TABLE {
            if let Some(name) = attribute(property.id) {
                assert_eq!(name, property.name);
            }
        }
    }

    fn sequences(folder: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                sequences(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "xml") {
                found.push(path);
            }
        }
    }

    /// The painter's value of a property, from the layer its own reader makes.
    fn painted(layer: &Json, kind: LayerKind, id: PropertyId) -> Option<Value> {
        let transform = &layer["transform"];
        let number = |value: &Json| value.as_f64();
        let pair = |value: &Json| Some([value.get(0)?.as_f64()?, value.get(1)?.as_f64()?]);
        Some(match id {
            PropertyId::Name => Value::Text(layer["name"].as_str().unwrap_or_default().into()),
            PropertyId::Position => {
                let whole = pair(&layer["position"]).unwrap_or_default();
                let rest = pair(&transform["translate"]).unwrap_or_default();
                Value::Pair([whole[0] + rest[0], whole[1] + rest[1]])
            }
            PropertyId::Pivot => Value::Pair(pair(&transform["pivot"]).unwrap_or_default()),
            PropertyId::Rotation => {
                Value::Number(number(&transform["rotation_degrees"]).unwrap_or_default())
            }
            PropertyId::Skew => {
                Value::Number(number(&transform["skew_degrees"]).unwrap_or_default())
            }
            PropertyId::Scale => {
                let both = number(&transform["scale"]);
                let each = |name: &str| number(&transform[name]).or(both).unwrap_or(1.);
                Value::Pair([each("scale_x"), each("scale_y")])
            }
            PropertyId::Blend => Value::Choice(
                layer["blend"]
                    .as_str()
                    .unwrap_or("source_over")
                    .replace('_', "-"),
            ),
            PropertyId::Fill => {
                let bytes = if kind == LayerKind::Text {
                    &layer["content"]["rgb"]
                } else {
                    layer["content"].get("fill")?
                };
                let byte = |at: usize| Some(bytes.get(at)?.as_u64()? as u8);
                Value::Colour(Colour {
                    rgb: [byte(0)?, byte(1)?, byte(2)?],
                    alpha: byte(3).unwrap_or(255),
                })
            }
            PropertyId::Copy => Value::Text(layer["content"]["text"].as_str()?.into()),
        })
    }

    fn agree(
        file: &std::path::Path,
        authored: &[Node],
        painted_layers: &[Json],
        checked: &mut usize,
    ) {
        assert_eq!(authored.len(), painted_layers.len(), "{}", file.display());
        for (node, layer) in authored.iter().zip(painted_layers) {
            let tag = layer["content"]["type"].as_str().unwrap();
            let kind = match tag {
                "label" => LayerKind::Text,
                "group" => LayerKind::Group,
                "transform_group" => LayerKind::TransformGroup,
                "scene3d" => LayerKind::Scene,
                other => kind_of(other).unwrap(),
            };
            assert_eq!(node.kind, kind, "{}", file.display());
            for (id, stated) in &node.values {
                // The painter's reader would have refused the file over a
                // value this one holds, so none is held here but a copy with
                // spans and a shape without a fill.
                let Some(value) = stated.constant() else {
                    continue;
                };
                let Some(drawn) = painted(layer, kind, *id) else {
                    continue;
                };
                assert_eq!(
                    value,
                    &drawn,
                    "{} {id:?} of {:?}",
                    file.display(),
                    layer["name"]
                );
                *checked += 1;
            }
            let children = layer["content"]["children"].as_array();
            agree(
                file,
                &node.children,
                children.map_or(&[], Vec::as_slice),
                checked,
            );
        }
    }

    /// Two readers open an artwork file until the painter reads through this
    /// one. Every value both give, in every example, is the same value.
    #[test]
    fn this_reader_and_the_painters_agree_on_every_example() -> Result<()> {
        let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples");
        let mut files = Vec::new();
        sequences(&examples, &mut files);
        let mut checked = 0;
        let mut read_files = 0;
        for file in files {
            let bytes = std::fs::read(&file)?;
            let Ok(text) = std::str::from_utf8(&bytes) else {
                continue;
            };
            if !text.contains("<sequence") {
                continue;
            }
            let painted_file = super::super::decode(&bytes)?;
            let authored = read(&bytes)?;
            let layers = painted_file["graphics"].as_array().unwrap();
            agree(&file, &authored.layers, layers, &mut checked);
            read_files += 1;
        }
        assert!(
            read_files >= 5 && checked >= 200,
            "{read_files} files, {checked} values"
        );
        Ok(())
    }
}
