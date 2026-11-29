//! What a film is made of, apart from how any file spells it.
//!
//! The editor, the wire and the host speak in these terms: a layer of a kind,
//! a property of a type, a value, and an edit. How a property is written in a
//! file, and where, belongs to the format that reads and writes the file. A
//! change of format changes that module and leaves this one.
use serde::Serialize;

/// The kinds of layer artwork holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LayerKind {
    Text,
    Group,
    TransformGroup,
    Scene,
    Rect,
    Path,
    Image,
    Svg,
    Video,
    Footage,
    Backdrop,
}

/// Straight sRGB with alpha, eight bits each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colour {
    pub rgb: [u8; 3],
    pub alpha: u8,
}

impl Colour {
    pub const WHITE: Self = Self {
        rgb: [255; 3],
        alpha: 255,
    };

    /// `#rrggbb`, or `#rrggbbaa` where it is not opaque.
    pub fn hex(self) -> String {
        let [r, g, b] = self.rgb;
        if self.alpha == 255 {
            format!("#{r:02x}{g:02x}{b:02x}")
        } else {
            format!("#{r:02x}{g:02x}{b:02x}{:02x}", self.alpha)
        }
    }

    pub fn from_hex(text: &str) -> Option<Self> {
        let hex = text.strip_prefix('#')?;
        if !hex.is_ascii() || !(hex.len() == 6 || hex.len() == 8) {
            return None;
        }
        let byte = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
        Some(Self {
            rgb: [byte(0)?, byte(2)?, byte(4)?],
            alpha: if hex.len() == 8 { byte(6)? } else { 255 },
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ValueType {
    Number,
    Pair,
    Colour,
    Text,
    Choice,
}

impl ValueType {
    /// The shape a value of this type has, for a message.
    pub fn described(self) -> &'static str {
        match self {
            Self::Number => "a number",
            Self::Pair => "two numbers",
            Self::Colour => "a colour as #rrggbb or #rrggbbaa",
            Self::Text => "a text",
            Self::Choice => "a word from its list",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Number(f64),
    Pair([f64; 2]),
    Colour(Colour),
    Text(String),
    /// A word from the property's list.
    Choice(String),
}

impl Value {
    pub fn kind(&self) -> ValueType {
        match self {
            Self::Number(_) => ValueType::Number,
            Self::Pair(_) => ValueType::Pair,
            Self::Colour(_) => ValueType::Colour,
            Self::Text(_) => ValueType::Text,
            Self::Choice(_) => ValueType::Choice,
        }
    }

    /// The value as a request or a reply carries it: a number, two numbers, a
    /// colour as `#rrggbb` or `#rrggbbaa`, and a text or a choice as a string.
    pub fn wire(&self) -> serde_json::Value {
        match self {
            Self::Number(number) => (*number).into(),
            Self::Pair(pair) => pair.to_vec().into(),
            Self::Colour(colour) => colour.hex().into(),
            Self::Text(text) | Self::Choice(text) => text.as_str().into(),
        }
    }

    /// Read a value of `kind` from a request. `None` where it is another shape.
    pub fn from_wire(kind: ValueType, wire: &serde_json::Value) -> Option<Self> {
        Some(match kind {
            ValueType::Number => Self::Number(wire.as_f64()?),
            ValueType::Pair => match wire.as_array()?.as_slice() {
                [x, y] => Self::Pair([x.as_f64()?, y.as_f64()?]),
                _ => return None,
            },
            ValueType::Colour => Self::Colour(Colour::from_hex(wire.as_str()?)?),
            ValueType::Text => Self::Text(wire.as_str()?.to_owned()),
            ValueType::Choice => Self::Choice(wire.as_str()?.to_owned()),
        })
    }
}

/// A property by what it is. Its name is in the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PropertyId {
    Name,
    Position,
    Pivot,
    Rotation,
    Skew,
    Scale,
    Blend,
    Fill,
    Copy,
}

/// The value a property has where a file states none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stock {
    Number(f64),
    Pair([f64; 2]),
    Colour(Colour),
    Text(&'static str),
    Choice(&'static str),
}

impl Stock {
    pub fn value(self) -> Value {
        match self {
            Self::Number(number) => Value::Number(number),
            Self::Pair(pair) => Value::Pair(pair),
            Self::Colour(colour) => Value::Colour(colour),
            Self::Text(text) => Value::Text(text.into()),
            Self::Choice(word) => Value::Choice(word.into()),
        }
    }
}

/// One row of the table: everything known about a property that does not
/// depend on a file.
#[derive(Clone, Copy, Debug)]
pub struct Property {
    pub id: PropertyId,
    /// The one name it has in a request, in the pane and in the documentation.
    pub name: &'static str,
    /// The part of a pane it is listed under: `layer`, `transform`,
    /// `compositing`, `fill` or `text`. The table keeps each group together.
    pub group: &'static str,
    pub kind: ValueType,
    pub default: Stock,
    /// The least and the most a number, or either number of a pair, may be.
    pub range: Option<[f64; 2]>,
    /// What a number counts: `px`, `deg`, or nothing for a factor.
    pub unit: Option<&'static str>,
    /// The words of a choice.
    pub choices: &'static [&'static str],
    /// Whether a text may run over several lines.
    pub lines: bool,
    /// Whether it may hold keys, once keys are edited.
    pub keyable: bool,
    /// The kinds of layer that have it. Every kind where empty.
    pub on: &'static [LayerKind],
}

const fn row(
    id: PropertyId,
    name: &'static str,
    group: &'static str,
    kind: ValueType,
    default: Stock,
) -> Property {
    Property {
        id,
        name,
        group,
        kind,
        default,
        range: None,
        unit: None,
        choices: &[],
        lines: false,
        keyable: false,
        on: &[],
    }
}

/// Every property the editor reads and sets, in the order a pane lists them.
// TODO(editor): Add the rest of a layer's values with the format they are
// written in: its size, its opacity, its stroke, a text's font and width.
pub const TABLE: [Property; 9] = [
    row(
        PropertyId::Name,
        "name",
        "layer",
        ValueType::Text,
        Stock::Text(""),
    ),
    Property {
        unit: Some("px"),
        keyable: true,
        ..row(
            PropertyId::Position,
            "position",
            "transform",
            ValueType::Pair,
            Stock::Pair([0.; 2]),
        )
    },
    Property {
        unit: Some("px"),
        ..row(
            PropertyId::Pivot,
            "pivot",
            "transform",
            ValueType::Pair,
            Stock::Pair([0.; 2]),
        )
    },
    Property {
        unit: Some("deg"),
        keyable: true,
        ..row(
            PropertyId::Rotation,
            "rotation",
            "transform",
            ValueType::Number,
            Stock::Number(0.),
        )
    },
    Property {
        unit: Some("deg"),
        // The painter draws a skew within a quarter turn either way.
        range: Some([-89.99, 89.99]),
        ..row(
            PropertyId::Skew,
            "skew",
            "transform",
            ValueType::Number,
            Stock::Number(0.),
        )
    },
    Property {
        keyable: true,
        ..row(
            PropertyId::Scale,
            "scale",
            "transform",
            ValueType::Pair,
            Stock::Pair([1.; 2]),
        )
    },
    Property {
        choices: &["source-over", "multiply", "destination-out"],
        ..row(
            PropertyId::Blend,
            "blend",
            "compositing",
            ValueType::Choice,
            Stock::Choice("source-over"),
        )
    },
    Property {
        on: &[LayerKind::Rect, LayerKind::Text],
        ..row(
            PropertyId::Fill,
            "fill",
            "fill",
            ValueType::Colour,
            Stock::Colour(Colour::WHITE),
        )
    },
    Property {
        lines: true,
        on: &[LayerKind::Text],
        ..row(
            PropertyId::Copy,
            "copy",
            "text",
            ValueType::Text,
            Stock::Text(""),
        )
    },
];

pub fn property(id: PropertyId) -> &'static Property {
    TABLE
        .iter()
        .find(|property| property.id == id)
        .expect("every property has a row")
}

pub fn property_named(name: &str) -> Option<&'static Property> {
    TABLE.iter().find(|property| property.name == name)
}

impl Property {
    pub fn applies_to(&self, kind: LayerKind) -> bool {
        self.on.is_empty() || self.on.contains(&kind)
    }

    /// Whether `value` is one this property may take, or why not.
    pub fn check(&self, value: &Value) -> Result<(), String> {
        let name = self.name;
        if value.kind() != self.kind {
            return Err(format!("{name} takes {}", self.kind.described()));
        }
        let in_range = |number: f64| {
            if !number.is_finite() {
                return Err(format!("{name} must be finite"));
            }
            match self.range {
                Some([least, most]) if !(least..=most).contains(&number) => {
                    Err(format!("{name} is from {least} to {most}"))
                }
                _ => Ok(()),
            }
        };
        match value {
            Value::Number(number) => in_range(*number)?,
            Value::Pair(pair) => {
                pair.iter().try_for_each(|number| in_range(*number))?;
                // TODO(editor): Allow a scale of zero once the painter draws it.
                if self.id == PropertyId::Scale && pair.contains(&0.) {
                    return Err("a scale of zero cannot be drawn yet".into());
                }
            }
            Value::Choice(word) => {
                if !self.choices.contains(&word.as_str()) {
                    return Err(format!("{name} is one of {}", self.choices.join(", ")));
                }
            }
            Value::Text(text) => {
                let breaks = |c: char| c == '\n' || c == '\t';
                if text
                    .chars()
                    .any(|c| c.is_control() && !(self.lines && breaks(c)))
                {
                    return Err(format!("{name} holds a character that cannot be written"));
                }
            }
            Value::Colour(_) => {}
        }
        Ok(())
    }
}

/// What a file says of one property of one layer.
#[derive(Clone, Debug, PartialEq)]
pub enum Stated {
    /// The file states this value.
    Written(Value),
    /// The file states none, and the layer has this one.
    Default(Value),
    /// The value changes over time. Keys cannot be edited yet.
    Keyed,
    /// The value cannot be read or set here, and why.
    Held(String),
}

impl Stated {
    /// The one value the property has at every frame.
    pub fn constant(&self) -> Option<&Value> {
        match self {
            Self::Written(value) | Self::Default(value) => Some(value),
            Self::Keyed | Self::Held(_) => None,
        }
    }
}

/// A layer as its file states it.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub kind: LayerKind,
    /// Each property the layer has, in the order of the table.
    pub values: Vec<(PropertyId, Stated)>,
    pub children: Vec<Node>,
}

impl Node {
    pub fn stated(&self, id: PropertyId) -> Option<&Stated> {
        self.values
            .iter()
            .find(|(property, _)| *property == id)
            .map(|(_, stated)| stated)
    }
}

/// Which layer of an artwork file. Today it is the layer's place among its
/// siblings, from the top down. Only a format turns it into a place in a text.
// TODO(editor): Address a layer by its id once the format writes one.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Address(Vec<usize>);

impl Address {
    pub fn place(indexes: &[usize]) -> Self {
        Self(indexes.to_vec())
    }

    pub fn indexes(&self) -> &[usize] {
        &self.0
    }
}

/// One artwork file as it states itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Authored {
    /// Whether it states what lies under its layers: a background or footage.
    /// Artwork that does is a shot. Artwork that does not shows the film.
    pub ground: bool,
    pub layers: Vec<Node>,
}

impl Authored {
    pub fn node(&self, address: &Address) -> Option<&Node> {
        let (first, rest) = address.indexes().split_first()?;
        let mut node = self.layers.get(*first)?;
        for index in rest {
            node = node.children.get(*index)?;
        }
        Some(node)
    }
}

/// One change to an artwork file. A format applies it to the text.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    Set {
        node: Address,
        property: PropertyId,
        value: Value,
    },
    /// Take a layer out, with everything inside it.
    Remove { node: Address },
}

/// A picture placed as the one layer of a new artwork file.
#[derive(Clone, Debug, PartialEq)]
pub struct NewArtwork {
    /// The colour under the layer, for artwork that is a shot.
    pub ground: Option<Colour>,
    pub name: String,
    /// The file the layer shows, as the artwork file will name it.
    pub source: String,
    pub position: [f64; 2],
    /// For a movie: how many frames it plays, and its size in pixels.
    pub movie: Option<(u32, [u32; 2])>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_reads_and_writes_six_or_eight_digits() {
        let amber = Colour::from_hex("#ffba64").unwrap();
        assert_eq!(amber.rgb, [0xff, 0xba, 0x64]);
        assert_eq!(amber.hex(), "#ffba64");
        assert_eq!(Colour::from_hex("#FFBA6480").unwrap().hex(), "#ffba6480");
        for wrong in ["ffba64", "#ffba6", "#ffba6g", "#ffba64800", "#ｆｆｂ"] {
            assert_eq!(Colour::from_hex(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_value_is_checked_against_its_row() {
        let rotation = property(PropertyId::Rotation);
        assert!(rotation.check(&Value::Number(720.)).is_ok());
        assert!(rotation.check(&Value::Number(f64::NAN)).is_err());
        assert!(rotation.check(&Value::Pair([1., 2.])).is_err());
        assert!(
            property(PropertyId::Skew)
                .check(&Value::Number(90.))
                .is_err()
        );
        let scale = property(PropertyId::Scale);
        assert!(scale.check(&Value::Pair([-1., 2.])).is_ok());
        assert!(scale.check(&Value::Pair([0., 2.])).is_err());
        let blend = property(PropertyId::Blend);
        assert!(blend.check(&Value::Choice("multiply".into())).is_ok());
        assert!(blend.check(&Value::Choice("screen".into())).is_err());
        // A name is one line. A copy may break.
        let broken = Value::Text("one\ntwo".into());
        assert!(property(PropertyId::Name).check(&broken).is_err());
        assert!(property(PropertyId::Copy).check(&broken).is_ok());
        assert!(
            property(PropertyId::Copy)
                .check(&Value::Text("bell\u{7}".into()))
                .is_err()
        );
    }

    #[test]
    fn every_row_states_a_default_of_its_own_type() {
        for property in TABLE {
            assert_eq!(property.default.value().kind(), property.kind);
            assert!(property.check(&property.default.value()).is_ok());
            assert_eq!(property_named(property.name).unwrap().id, property.id);
        }
    }

    #[test]
    fn a_group_is_listed_together() {
        // A pane draws one heading for each run of a group.
        let mut seen: Vec<&str> = Vec::new();
        for property in TABLE {
            if seen.last() != Some(&property.group) {
                assert!(
                    !seen.contains(&property.group),
                    "{} is apart from its group",
                    property.name
                );
                seen.push(property.group);
            }
        }
        assert_eq!(seen, ["layer", "transform", "compositing", "fill", "text"]);
    }

    #[test]
    fn a_value_crosses_the_wire_by_its_type() {
        let cases = [
            (Value::Number(12.5), serde_json::json!(12.5)),
            (Value::Pair([120., 80.]), serde_json::json!([120.0, 80.0])),
            (
                Value::Colour(Colour::from_hex("#10203080").unwrap()),
                serde_json::json!("#10203080"),
            ),
            (Value::Text("A & B".into()), serde_json::json!("A & B")),
            (
                Value::Choice("multiply".into()),
                serde_json::json!("multiply"),
            ),
        ];
        for (value, wire) in cases {
            assert_eq!(value.wire(), wire);
            assert_eq!(Value::from_wire(value.kind(), &wire), Some(value));
        }
        assert_eq!(
            Value::from_wire(ValueType::Number, &serde_json::json!("12")),
            None
        );
        assert_eq!(
            Value::from_wire(ValueType::Pair, &serde_json::json!([1, 2, 3])),
            None
        );
    }
}
