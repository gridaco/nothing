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
    Address, Authored, Colour, Easing, Edit, Key, LayerKind, NewArtwork, Node, Property,
    PropertyId, Stated, TABLE, Value, ValueType, property,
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

/// How this format keys a property.
struct Keying {
    /// The `<animate>` name that holds each number of the value.
    tracks: &'static [&'static str],
    /// Whether a key is counted from the value the attribute states, as a
    /// `translate` is from a `position`. Where it is not, a keyed property
    /// has no attribute.
    offset: bool,
    /// Other ways a file keys the property, which are edited in the file:
    /// `<animate>` names, and whether grouped pose keys do.
    other: &'static [&'static str],
    poses: bool,
}

fn keying(id: PropertyId) -> Keying {
    let none = Keying {
        tracks: &[],
        offset: false,
        other: &[],
        poses: false,
    };
    match id {
        PropertyId::Position => Keying {
            tracks: &["translate-x", "translate-y"],
            offset: true,
            poses: true,
            ..none
        },
        PropertyId::Rotation => Keying {
            tracks: &["rotation"],
            ..none
        },
        PropertyId::Scale => Keying {
            other: &["scale", "scale-x", "scale-y"],
            poses: true,
            ..none
        },
        _ => none,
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

/// The value read back from a finite number written by this editor.
pub fn written_number(value: f64) -> f64 {
    number_text(value)
        .parse()
        .expect("a written number reads back")
}

/// No more decimals than a file keeps, so a sum reads as it would be written.
fn tidy(value: f64) -> f64 {
    (value * 10_000.).round() / 10_000. + 0.
}

fn matches_written_number(value: f64, written: &str) -> bool {
    number_text(value) == written
}

/// The stored offset for a key with the requested absolute value. A key that
/// keeps its written value also keeps any original precision in the source.
pub fn key_offset(base: f64, value: f64, previous: Option<f64>) -> f64 {
    let offset = tidy(value - base);
    previous
        .filter(|original| matches_written_number(*original, &number_text(offset)))
        .unwrap_or(offset)
}

/// The absolute value read from a key and its unchanged base attribute.
pub fn keyed_value(base: f64, offset: f64) -> f64 {
    tidy(base + offset)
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

/// The `<animate>` child of a layer that keys `name`.
fn track<'a, 'i>(element: Element<'a, 'i>, name: &str) -> Option<Element<'a, 'i>> {
    element.children().find(|child| {
        child.is_element()
            && child.tag_name().name() == "animate"
            && child.attribute("attributeName") == Some(name)
    })
}

/// One `<key>` of a track that holds a number.
struct Mark<'a, 'i> {
    frame: u32,
    value: f64,
    easing: Easing,
    element: Element<'a, 'i>,
}

fn easing_of(text: &str) -> Option<Easing> {
    match text {
        "linear" => return Some(Easing::Linear),
        "hold" => return Some(Easing::Hold),
        _ => {}
    }
    let inner = text.strip_prefix("cubic(")?.strip_suffix(')')?;
    match numbers(inner)?.as_slice() {
        [x1, y1, x2, y2] => Some(Easing::Cubic([*x1, *y1, *x2, *y2])),
        _ => None,
    }
    .filter(|easing| easing.check().is_ok())
}

fn easing_text(easing: Easing) -> Option<String> {
    match easing {
        Easing::Linear => None,
        Easing::Hold => Some("hold".into()),
        Easing::Cubic(points) => Some(format!("cubic({})", points.map(number_text).join(" "))),
    }
}

/// The keys of a track, in the order of their frames. `None` where the track
/// holds anything this module does not write.
fn marks<'a, 'i>(animate: Element<'a, 'i>) -> Option<Vec<Mark<'a, 'i>>> {
    let mut found: Vec<Mark> = Vec::new();
    for child in animate.children() {
        if !child.is_element() {
            continue;
        }
        if child.tag_name().name() != "key" {
            return None;
        }
        let frame: u32 = child.attribute("frame")?.parse().ok()?;
        if found.last().is_some_and(|last| last.frame >= frame) {
            return None;
        }
        let value = match numbers(child.attribute("value")?)?.as_slice() {
            [value] => *value,
            _ => return None,
        };
        let easing = match child.attribute("ease") {
            Some(text) => easing_of(text)?,
            None => Easing::Linear,
        };
        found.push(Mark {
            frame,
            value,
            easing,
            element: child,
        });
    }
    (!found.is_empty()).then_some(found)
}

/// The value the attribute of a property states, or its default.
fn constant(element: Element, kind: LayerKind, property: &Property) -> Stated {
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

/// The keys of a property whose tracks hold one number each, with every
/// number of a key at one frame and under one easing.
fn keys_of(element: Element, property: &Property, base: &[f64]) -> Result<Vec<Key>, String> {
    let name = property.name;
    let keying = keying(property.id);
    let mut axes: Vec<Option<Vec<Mark>>> = Vec::new();
    for track_name in keying.tracks {
        axes.push(match track(element, track_name) {
            Some(animate) => Some(marks(animate).ok_or_else(|| {
                format!("{name} has keys that cannot be read here, and are edited in its file")
            })?),
            None => None,
        });
    }
    let first = axes.iter().flatten().next().expect("a keyed property");
    let alike = axes.iter().flatten().all(|marks| {
        marks.len() == first.len()
            && marks
                .iter()
                .zip(first)
                .all(|(a, b)| a.frame == b.frame && a.easing == b.easing)
    });
    if !alike {
        return Err(format!(
            "{name} is keyed on each axis apart, which is edited in its file"
        ));
    }
    Ok((0..first.len())
        .map(|at| {
            // An axis with no track of its own stays where the attribute puts it.
            let number = |axis: usize| {
                let offset = axes[axis].as_ref().map_or(0., |marks| marks[at].value);
                keyed_value(base.get(axis).copied().unwrap_or_default(), offset)
            };
            Key {
                frame: first[at].frame,
                value: if axes.len() == 2 {
                    Value::Pair([number(0), number(1)])
                } else {
                    Value::Number(number(0))
                },
                easing: first[at].easing,
            }
        })
        .collect())
}

fn stated(element: Element, kind: LayerKind, property: &Property) -> Stated {
    let name = property.name;
    let keying = keying(property.id);
    if property.id == PropertyId::Position && part(element, "text-anchor").is_some() {
        return Stated::Held("the layer follows a point of a text".into());
    }
    if keying.poses && part(element, "motion").is_some() {
        return Stated::Held(format!(
            "{name} is keyed by grouped poses, which are edited in its file"
        ));
    }
    if keying
        .other
        .iter()
        .any(|other| track(element, other).is_some())
    {
        return Stated::Held(format!(
            "{name} is keyed, and its keys are edited in its file"
        ));
    }
    if !keying
        .tracks
        .iter()
        .any(|name| track(element, name).is_some())
    {
        return constant(element, kind, property);
    }
    let base = match constant(element, kind, property) {
        Stated::Held(reason) => return Stated::Held(reason),
        Stated::Written(Value::Pair(pair)) | Stated::Default(Value::Pair(pair))
            if keying.offset =>
        {
            pair.to_vec()
        }
        _ => Vec::new(),
    };
    match keys_of(element, property, &base) {
        Ok(keys) => Stated::Keyed(keys),
        Err(reason) => Stated::Held(reason),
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

/// Set properties of one layer, in the order given. A property that was
/// keyed loses its tracks.
fn set(bytes: &[u8], address: &Address, edits: &[(PropertyId, &Value)]) -> Result<Vec<u8>> {
    let document = site::parse(bytes)?;
    let element = site::find(&document, address.indexes())?;
    let kind = kind_of(element.tag_name().name()).expect("an address finds a layer");
    let mut attributes: Vec<(&str, String)> = Vec::new();
    let mut splices = Vec::new();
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
            Stated::Held(reason) => bail!(reason),
            Stated::Keyed(_) => {
                for track_name in keying(id).tracks {
                    if let Some(animate) = track(element, track_name) {
                        splices.push(site::cut(bytes, animate));
                    }
                }
            }
            Stated::Written(_) | Stated::Default(_) => {}
        }
        match (attribute(id), value) {
            (Some(attribute), value) => {
                attributes.push((attribute, written(property, kind, value)?))
            }
            (None, Value::Text(text)) => copy = Some(text.as_str()),
            (None, _) => bail!("{name} is a text"),
        }
    }
    let pairs: Vec<(&str, Option<&str>)> = attributes
        .iter()
        .map(|(name, value)| (*name, Some(value.as_str())))
        .collect();
    splices.extend(site::attributes(bytes, element, &pairs)?);
    let mut output = site::spliced(bytes, splices);
    if let Some(text) = copy {
        output = site::set_child_text(&output, address.indexes(), "copy", text)?;
    }
    Ok(output)
}

/// Leave one property of one layer unstated. Its attribute and its tracks go.
fn cleared(bytes: &[u8], address: &Address, id: PropertyId) -> Result<Vec<u8>> {
    let document = site::parse(bytes)?;
    let element = site::find(&document, address.indexes())?;
    let kind = kind_of(element.tag_name().name()).expect("an address finds a layer");
    let property = property(id);
    let name = property.name;
    ensure!(
        property.applies_to(kind),
        "<{}> has no {name}",
        element.tag_name().name()
    );
    let Some(attribute) = attribute(id) else {
        bail!("{name} cannot be left unstated");
    };
    if let Stated::Held(reason) = stated(element, kind, property) {
        bail!("{reason}");
    }
    let mut splices = site::attributes(bytes, element, &[(attribute, None)])?;
    for track_name in keying(id).tracks {
        if let Some(animate) = track(element, track_name) {
            splices.push(site::cut(bytes, animate));
        }
    }
    Ok(site::spliced(bytes, splices))
}

fn key_text(frame: u32, value: f64, easing: Easing) -> String {
    let ease = easing_text(easing)
        .map(|ease| format!(" ease=\"{ease}\""))
        .unwrap_or_default();
    format!(
        "<key frame=\"{frame}\" value=\"{}\"{ease}/>",
        number_text(value)
    )
}

/// The splices that leave a track with the keys `next` and no others. A key
/// that stays keeps every byte but a value or an easing that changed. A new
/// key is parted from its neighbour as the keys beside it are.
fn track_splices(
    bytes: &[u8],
    marks: &[Mark],
    next: &[(u32, f64, Easing)],
) -> Result<Vec<site::Splice>> {
    let text = |&(frame, value, easing): &(u32, f64, Easing)| key_text(frame, value, easing);
    let wanted = |frame: u32| next.iter().find(|key| key.0 == frame);
    let kept: Vec<&Mark> = marks
        .iter()
        .filter(|mark| wanted(mark.frame).is_some())
        .collect();
    let (Some(first), Some(last)) = (marks.first(), marks.last()) else {
        bail!("a track has at least one key");
    };
    if kept.is_empty() {
        // None stays, so the new keys stand where the old ones stood.
        let between = site::lead(bytes, first.element);
        let all: Vec<String> = next.iter().map(text).collect();
        return Ok(vec![(
            first.element.range().start..last.element.range().end,
            all.join(between),
        )]);
    }
    let mut splices = Vec::new();
    for mark in marks {
        let range = mark.element.range();
        match wanted(mark.frame) {
            None => {
                let lead = site::lead(bytes, mark.element).len();
                splices.push((range.start - lead..range.end, String::new()));
            }
            Some(&(_, value, easing)) => {
                let number = number_text(value);
                let ease = easing_text(easing);
                let mut values: Vec<(&str, Option<&str>)> = Vec::new();
                if !matches_written_number(mark.value, &number) {
                    values.push(("value", Some(&number)));
                }
                if mark.easing != easing {
                    values.push(("ease", ease.as_deref()));
                }
                splices.extend(site::attributes(bytes, mark.element, &values)?);
            }
        }
    }
    // Each new key goes after the nearest key before it that stays, or
    // before the first that stays.
    let mut before = String::new();
    let mut after: Vec<String> = vec![String::new(); kept.len()];
    for key in next {
        if marks.iter().any(|mark| mark.frame == key.0) {
            continue;
        }
        match kept.iter().rposition(|mark| mark.frame < key.0) {
            Some(at) => {
                after[at].push_str(site::lead(bytes, kept[at].element));
                after[at].push_str(&text(key));
            }
            None => {
                before.push_str(&text(key));
                before.push_str(site::lead(bytes, kept[0].element));
            }
        }
    }
    if !before.is_empty() {
        let start = kept[0].element.range().start;
        splices.push((start..start, before));
    }
    for (mark, text) in kept.iter().zip(after) {
        if !text.is_empty() {
            let end = mark.element.range().end;
            splices.push((end..end, text));
        }
    }
    Ok(splices)
}

/// Give one property of one layer `keys` and no others.
fn keyed(bytes: &[u8], address: &Address, id: PropertyId, keys: &[Key]) -> Result<Vec<u8>> {
    let document = site::parse(bytes)?;
    let element = site::find(&document, address.indexes())?;
    let kind = kind_of(element.tag_name().name()).expect("an address finds a layer");
    let property = property(id);
    let name = property.name;
    let keying = keying(id);
    ensure!(
        property.applies_to(kind),
        "<{}> has no {name}",
        element.tag_name().name()
    );
    ensure!(
        property.keyable && !keying.tracks.is_empty(),
        "{name} cannot be keyed"
    );
    ensure!(!keys.is_empty(), "a keyed value has at least one key");
    ensure!(
        keys.windows(2).all(|pair| pair[0].frame < pair[1].frame),
        "no two keys of {name} are at one frame"
    );
    for key in keys {
        if let Err(reason) = property.check(&key.value).and(key.easing.check()) {
            bail!(reason);
        }
    }
    let was = stated(element, kind, property);
    if let Stated::Held(reason) = &was {
        bail!("{reason}");
    }
    let base = match constant(element, kind, property) {
        Stated::Written(Value::Pair(pair)) | Stated::Default(Value::Pair(pair))
            if keying.offset =>
        {
            pair
        }
        _ => [0.; 2],
    };
    let mut splices = Vec::new();
    // A property keyed whole has no attribute beside its keys.
    if !keying.offset
        && let Some(attribute) = attribute(id)
    {
        splices.extend(site::attributes(bytes, element, &[(attribute, None)])?);
    }
    let fresh = !matches!(was, Stated::Keyed(_));
    let mut lines = Vec::new();
    for (axis, track_name) in keying.tracks.iter().enumerate() {
        let next: Vec<(u32, f64, Easing)> = keys
            .iter()
            .map(|key| {
                let number = match &key.value {
                    Value::Number(number) => *number,
                    Value::Pair(pair) => pair[axis],
                    _ => unreachable!("a keyed value is a number or two"),
                };
                (key.frame, key_offset(base[axis], number, None), key.easing)
            })
            .collect();
        match track(element, track_name) {
            Some(animate) => {
                let marks = marks(animate).expect("the keys were read");
                splices.extend(track_splices(bytes, &marks, &next)?);
            }
            // An axis that stays where the attribute puts it needs no track,
            // beside one that has a track.
            None if fresh || next.iter().any(|key| key.1 != 0.) => {
                lines.push(format!("<animate attributeName=\"{track_name}\">"));
                lines.extend(next.iter().map(|&(frame, value, easing)| {
                    format!("  {}", key_text(frame, value, easing))
                }));
                lines.push("</animate>".into());
            }
            None => {}
        }
    }
    if !lines.is_empty() {
        let last = element
            .children()
            .filter(|child| child.is_element() && child.tag_name().name() == "animate")
            .last();
        splices.push(site::children(bytes, element, last, &lines)?);
    }
    Ok(site::spliced(bytes, splices))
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
            Edit::Keys {
                node,
                property,
                keys,
            } => {
                text = keyed(&text, node, *property, keys)?;
                at += 1;
            }
            Edit::Clear { node, property } => {
                text = cleared(&text, node, *property)?;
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
        assert_eq!(
            plate.stated(PropertyId::Rotation),
            Some(&Stated::Keyed(vec![Key {
                frame: 0,
                value: Value::Number(0.),
                easing: Easing::Linear,
            }]))
        );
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
        assert!(held(posed, PropertyId::Position).contains("grouped poses"));
        assert!(held(posed, PropertyId::Scale).contains("grouped poses"));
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

    const MOVING: &str = r##"<sequence>
  <rect name="Card" position="10 20" width="8" height="8">
    <animate attributeName="rotation">
      <key frame="0" value="0" ease="hold"/>
      <key frame="12" value="90"/>
    </animate>
    <animate attributeName="translate-x"><key frame="4" value="0"/><key frame="8" value="30.5" ease="cubic(0.42 0 1 1)"/></animate>
    <animate attributeName="translate-y"><key frame="4" value="-5"/><key frame="8" value="0" ease="cubic(0.42 0 1 1)"/></animate>
  </rect>
  <rect rotation="30" width="8" height="8"/>
  <rect position="3 4"><animate attributeName="translate-x"><key frame="2" value="6"/></animate></rect>
  <rect><animate attributeName="translate-x"><key frame="2" value="6"/></animate>
    <animate attributeName="translate-y"><key frame="3" value="6"/></animate></rect>
  <rect><animate attributeName="scale"><key frame="0" value="2"/></animate></rect>
</sequence>
"##;

    fn number_key(frame: u32, value: f64, easing: Easing) -> Key {
        Key {
            frame,
            value: Value::Number(value),
            easing,
        }
    }

    fn pair_key(frame: u32, value: [f64; 2], easing: Easing) -> Key {
        Key {
            frame,
            value: Value::Pair(value),
            easing,
        }
    }

    fn keys_of_layer(text: &str, indexes: &[usize], property: PropertyId) -> Vec<Key> {
        let art = read(text.as_bytes()).unwrap();
        match art.node(&place(indexes)).unwrap().stated(property) {
            Some(Stated::Keyed(keys)) => keys.clone(),
            other => panic!("{property:?} is {other:?}"),
        }
    }

    fn key_all(
        text: &str,
        indexes: &[usize],
        property: PropertyId,
        keys: Vec<Key>,
    ) -> Result<String> {
        let edit = Edit::Keys {
            node: place(indexes),
            property,
            keys,
        };
        Ok(String::from_utf8(apply(text.as_bytes(), &[edit])?)?)
    }

    #[test]
    fn keys_read_as_values_of_the_property_they_move() -> Result<()> {
        let ease_in = Easing::Cubic([0.42, 0., 1., 1.]);
        assert_eq!(
            keys_of_layer(MOVING, &[0], PropertyId::Rotation),
            [
                number_key(0, 0., Easing::Hold),
                number_key(12, 90., Easing::Linear)
            ]
        );
        // A key of a position is counted from the position the layer states.
        assert_eq!(
            keys_of_layer(MOVING, &[0], PropertyId::Position),
            [
                pair_key(4, [10., 15.], Easing::Linear),
                pair_key(8, [40.5, 20.], ease_in)
            ]
        );
        // One axis keyed leaves the other where the layer states it.
        assert_eq!(
            keys_of_layer(MOVING, &[2], PropertyId::Position),
            [pair_key(2, [9., 4.], Easing::Linear)]
        );
        let art = read(MOVING.as_bytes())?;
        let held = |at: usize, id| match art.layers[at].stated(id) {
            Some(Stated::Held(reason)) => reason.clone(),
            other => panic!("{id:?} is {other:?}"),
        };
        assert!(held(3, PropertyId::Position).contains("each axis apart"));
        assert!(held(4, PropertyId::Scale).contains("edited in its file"));
        Ok(())
    }

    #[test]
    fn a_key_changed_leaves_every_other_byte() -> Result<()> {
        let rotation = keys_of_layer(MOVING, &[0], PropertyId::Rotation);
        // A value, and an easing taken off and put on.
        let mut next = rotation.clone();
        next[0] = number_key(0, 15.5, Easing::Linear);
        next[1].easing = Easing::Hold;
        assert_eq!(
            key_all(MOVING, &[0], PropertyId::Rotation, next)?,
            MOVING
                .replace(
                    r#"<key frame="0" value="0" ease="hold"/>"#,
                    r#"<key frame="0" value="15.5"/>"#
                )
                .replace(
                    r#"<key frame="12" value="90"/>"#,
                    r#"<key frame="12" value="90" ease="hold"/>"#
                )
        );
        // A key between two, one before the first and one after the last,
        // each on a line as its neighbours are.
        let mut next = rotation.clone();
        next.insert(1, number_key(6, 45., Easing::Linear));
        next.push(number_key(20, 0., Easing::Linear));
        let added = key_all(MOVING, &[0], PropertyId::Rotation, next)?;
        assert_eq!(
            added,
            MOVING.replace(
                "      <key frame=\"12\" value=\"90\"/>\n",
                "      <key frame=\"6\" value=\"45\"/>\n      <key frame=\"12\" value=\"90\"/>\n      <key frame=\"20\" value=\"0\"/>\n"
            )
        );
        // Taken away again, the file is as it was.
        assert_eq!(
            key_all(&added, &[0], PropertyId::Rotation, rotation.clone())?,
            MOVING
        );
        // A key moved is one taken away and one put in.
        let moved = vec![number_key(3, 0., Easing::Hold), rotation[1].clone()];
        assert_eq!(
            key_all(MOVING, &[0], PropertyId::Rotation, moved)?,
            MOVING.replace(
                r#"<key frame="0" value="0" ease="hold"/>"#,
                r#"<key frame="3" value="0" ease="hold"/>"#
            )
        );
        // Every key moved: the new ones stand where the old ones stood.
        let both = vec![
            number_key(1, 0., Easing::Hold),
            number_key(13, 90., Easing::Linear),
        ];
        assert_eq!(
            key_all(MOVING, &[0], PropertyId::Rotation, both)?,
            MOVING
                .replace(r#"frame="0" value="0""#, r#"frame="1" value="0""#)
                .replace(r#"frame="12" value="90""#, r#"frame="13" value="90""#)
        );
        // Keys written on one line stay on one line, on both axes.
        let mut position = keys_of_layer(MOVING, &[0], PropertyId::Position);
        position.insert(0, pair_key(0, [10., 20.], Easing::Linear));
        position[2] = pair_key(8, [50., 20.], Easing::Linear);
        assert_eq!(
            key_all(MOVING, &[0], PropertyId::Position, position)?,
            MOVING
                .replace(
                    r#"<key frame="4" value="0"/><key frame="8" value="30.5" ease="cubic(0.42 0 1 1)"/>"#,
                    r#"<key frame="0" value="0"/><key frame="4" value="0"/><key frame="8" value="40"/>"#
                )
                .replace(
                    r#"<key frame="4" value="-5"/><key frame="8" value="0" ease="cubic(0.42 0 1 1)"/>"#,
                    r#"<key frame="0" value="0"/><key frame="4" value="-5"/><key frame="8" value="0"/>"#
                )
        );
        Ok(())
    }

    #[test]
    fn a_value_takes_keys_and_gives_them_up() -> Result<()> {
        // A turn keyed whole has no attribute beside its keys.
        let keyed = key_all(
            MOVING,
            &[1],
            PropertyId::Rotation,
            vec![
                number_key(5, 30., Easing::Linear),
                number_key(9, 60., Easing::Hold),
            ],
        )?;
        assert_eq!(
            keyed,
            MOVING.replace(
                "  <rect rotation=\"30\" width=\"8\" height=\"8\"/>\n",
                "  <rect width=\"8\" height=\"8\">\n    <animate attributeName=\"rotation\">\n      <key frame=\"5\" value=\"30\"/>\n      <key frame=\"9\" value=\"60\" ease=\"hold\"/>\n    </animate>\n  </rect>\n"
            )
        );
        // A position keeps what it states, and its keys are counted from it.
        // New tracks stand after the ones the layer has.
        let moved = key_all(
            &keyed,
            &[1],
            PropertyId::Position,
            vec![pair_key(5, [0., 0.], Easing::Linear)],
        )?;
        assert_eq!(
            moved,
            keyed.replace(
                "    </animate>\n  </rect>\n  <rect position=\"3 4\">",
                "    </animate>\n    <animate attributeName=\"translate-x\">\n      <key frame=\"5\" value=\"0\"/>\n    </animate>\n    <animate attributeName=\"translate-y\">\n      <key frame=\"5\" value=\"0\"/>\n    </animate>\n  </rect>\n  <rect position=\"3 4\">"
            )
        );
        // An axis with no track takes one when a key leaves the stated place on it.
        let lifted = key_all(
            MOVING,
            &[2],
            PropertyId::Position,
            vec![
                pair_key(2, [9., 4.], Easing::Linear),
                pair_key(6, [9., 1.5], Easing::Linear),
            ],
        )?;
        assert_eq!(
            keys_of_layer(&lifted, &[2], PropertyId::Position),
            [
                pair_key(2, [9., 4.], Easing::Linear),
                pair_key(6, [9., 1.5], Easing::Linear)
            ]
        );
        assert!(
            lifted.contains(r#"<key frame="2" value="6"/><key frame="6" value="6"/></animate>"#)
        );
        assert!(lifted.contains(
            "\n    <animate attributeName=\"translate-y\">\n      <key frame=\"2\" value=\"0\"/>\n      <key frame=\"6\" value=\"-2.5\"/>\n    </animate></rect>"
        ));
        // One value for every frame takes the keys away.
        assert_eq!(
            set_one(MOVING, &[0], PropertyId::Rotation, Value::Number(45.))?,
            MOVING.replace(
                "width=\"8\" height=\"8\">\n    <animate attributeName=\"rotation\">\n      <key frame=\"0\" value=\"0\" ease=\"hold\"/>\n      <key frame=\"12\" value=\"90\"/>\n    </animate>\n",
                "width=\"8\" height=\"8\" rotation=\"45\">\n"
            )
        );
        let still = set_one(MOVING, &[0], PropertyId::Position, Value::Pair([1., 2.]))?;
        assert!(!still.contains("translate-x\"><key frame=\"4\""));
        assert_eq!(
            read(still.as_bytes())?.layers[0].stated(PropertyId::Position),
            Some(&Stated::Written(Value::Pair([1., 2.])))
        );
        Ok(())
    }

    #[test]
    fn a_value_cleared_is_left_unstated() -> Result<()> {
        let clear = |text: &str, indexes: &[usize], property| -> Result<String> {
            let edit = Edit::Clear {
                node: place(indexes),
                property,
            };
            Ok(String::from_utf8(apply(text.as_bytes(), &[edit])?)?)
        };
        // The attribute goes with the space before it.
        assert_eq!(
            clear(MOVING, &[1], PropertyId::Rotation)?,
            MOVING.replace(r#"<rect rotation="30" width"#, "<rect width")
        );
        // A value set and cleared leaves the file as it was.
        let set = set_one(MOVING, &[2], PropertyId::Skew, Value::Number(12.))?;
        assert_eq!(clear(&set, &[2], PropertyId::Skew)?, MOVING);
        // A value that is not stated stays so.
        assert_eq!(clear(MOVING, &[2], PropertyId::Rotation)?, MOVING);
        // A keyed value loses its tracks too.
        let still = clear(MOVING, &[0], PropertyId::Position)?;
        assert_eq!(
            read(still.as_bytes())?.layers[0].stated(PropertyId::Position),
            Some(&Stated::Default(Value::Pair([0.; 2])))
        );
        assert!(!still.contains("translate-x\"><key frame=\"4\""));
        assert!(clear(MOVING, &[4], PropertyId::Scale).is_err());
        Ok(())
    }

    #[test]
    fn keys_a_layer_cannot_take_are_refused() {
        let refused = |indexes: &[usize], property, keys| {
            key_all(MOVING, indexes, property, keys)
                .unwrap_err()
                .to_string()
        };
        let one = || vec![number_key(0, 1., Easing::Linear)];
        assert!(refused(&[1], PropertyId::Skew, one()).contains("cannot be keyed"));
        assert!(refused(&[1], PropertyId::Rotation, vec![]).contains("at least one key"));
        let twice = vec![
            number_key(4, 1., Easing::Linear),
            number_key(4, 2., Easing::Linear),
        ];
        assert!(refused(&[1], PropertyId::Rotation, twice).contains("one frame"));
        let wild = vec![number_key(0, 1., Easing::Cubic([0., 0., 2., 1.]))];
        assert!(refused(&[1], PropertyId::Rotation, wild).contains("from 0 to 1"));
        let pair = vec![pair_key(0, [1., 2.], Easing::Linear)];
        assert!(refused(&[1], PropertyId::Rotation, pair.clone()).contains("a number"));
        assert!(refused(&[3], PropertyId::Position, pair).contains("each axis apart"));
        // A value held cannot be set either.
        assert!(
            set_one(MOVING, &[4], PropertyId::Scale, Value::Pair([1., 1.]))
                .unwrap_err()
                .to_string()
                .contains("edited in its file")
        );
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

    /// The painter's value of a keyed property at one of its keys.
    fn painted_key(layer: &Json, id: PropertyId, at: usize, frame: u32) -> Value {
        let channels = &layer["channels"];
        let number = |name: &str| {
            let keys = channels[name].as_array()?;
            assert_eq!(keys[at]["frame"].as_u64(), Some(u64::from(frame)));
            keys[at]["value"].as_f64()
        };
        match id {
            PropertyId::Rotation => Value::Number(number("rotation").unwrap()),
            PropertyId::Position => {
                let Some(Value::Pair(base)) = painted(layer, LayerKind::Rect, id) else {
                    unreachable!()
                };
                let on = |axis: usize, name: &str| tidy(base[axis] + number(name).unwrap_or(0.));
                Value::Pair([on(0, "x"), on(1, "y")])
            }
            other => panic!("{other:?} is not keyed here"),
        }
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
                if let Stated::Keyed(keys) = stated {
                    for (at, key) in keys.iter().enumerate() {
                        assert_eq!(
                            key.value,
                            painted_key(layer, *id, at, key.frame),
                            "{} {id:?} of {:?}",
                            file.display(),
                            layer["name"]
                        );
                        *checked += 1;
                    }
                    continue;
                }
                // The painter's reader would have refused the file over a
                // value this one holds, so none is held here but a copy with
                // spans, a shape without a fill, and keys edited in the file.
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
