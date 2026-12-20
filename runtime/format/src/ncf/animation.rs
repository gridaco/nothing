//! Typed scalar edits splice the authored animation without reserializing the scene.
use super::UnqualifiedAttributes;
use super::{
    ExactTime, FrameRate, NcfDocument, finite, node_at,
    sample::parse_easing,
    scene_rate,
    source::{Splice, attributes, cut, escaped, lead, spliced},
    time::key_time,
};
use crate::model::Easing;
use anyhow::{Context, Result, ensure};
use roxmltree::Node;
use std::collections::BTreeSet;

#[derive(Clone, Debug)]
pub struct ScalarKeyframe {
    pub time: ExactTime,
    pub value: f64,
    /// The terminal key has no outgoing segment.
    pub easing: Option<Easing>,
}

pub enum ScalarAnimationEdit {
    Enable {
        at: ExactTime,
        companion: ExactTime,
        value: f64,
    },
    Disable(f64),
    Set {
        at: ExactTime,
        value: f64,
    },
    Move {
        from: ExactTime,
        to: ExactTime,
    },
    Remove(ExactTime),
    Ease {
        at: ExactTime,
        easing: Easing,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AddressUnit {
    Frames,
    Seconds,
}

struct Key<'a, 'input> {
    state: ScalarKeyframe,
    unit: AddressUnit,
    original: Option<Node<'a, 'input>>,
    stationary: bool,
}

impl<'a, 'input> Key<'a, 'input> {
    fn stationary(&self) -> Option<Node<'a, 'input>> {
        self.original.filter(|_| self.stationary)
    }
}

type Track<'a, 'input> = (Node<'a, 'input>, Vec<Key<'a, 'input>>);

fn track<'a, 'input>(
    owner: Node<'a, 'input>,
    name: &str,
    rate: &FrameRate,
) -> Result<Option<Track<'a, 'input>>> {
    let mut tracks = owner.children().filter(|node| {
        node.has_tag_name("animate") && node.unqualified_attribute("attributeName") == Some(name)
    });
    let Some(track) = tracks.next() else {
        return Ok(None);
    };
    ensure!(tracks.next().is_none(), "multiple tracks own {name}");
    ensure!(
        ncf_motion::Action::for_track(track, rate)
            .map_err(anyhow::Error::msg)?
            .is_none(),
        "edit an action's local keys or play times directly"
    );
    let mut nodes = track.children().filter(Node::is_element).peekable();
    let mut keys = Vec::new();
    while let Some(node) = nodes.next() {
        let last = nodes.peek().is_none();
        let easing = parse_easing(node, last)?;
        keys.push(Key {
            state: ScalarKeyframe {
                time: key_time(node, rate)?,
                value: finite(
                    node.unqualified_attribute("value")
                        .context("missing key value")?,
                )?,
                easing: (!last).then_some(easing),
            },
            unit: if node.has_unqualified_attribute("frame") {
                AddressUnit::Frames
            } else {
                AddressUnit::Seconds
            },
            original: Some(node),
            stationary: true,
        });
    }
    ensure!(keys.len() >= 2, "a scalar track requires at least two keys");
    ensure!(
        keys.windows(2)
            .all(|pair| pair[0].state.time < pair[1].state.time),
        "key times must be strictly increasing"
    );
    Ok(Some((track, keys)))
}

/// Read the keys of one scalar track. A property with multiple simultaneous
/// tracks needs a track-specific editor address and is refused here.
pub fn scalar_keyframes(owner: Node, name: &str, rate: &FrameRate) -> Result<Vec<ScalarKeyframe>> {
    Ok(track(owner, name, rate)?
        .map(|(_, keys)| keys.into_iter().map(|key| key.state).collect())
        .unwrap_or_default())
}

impl NcfDocument {
    /// Edit one scalar track. `project_rate` is used to give a previously
    /// untimed scene an authored frame rate when its first track is created.
    pub fn edit_scalar_animation(
        &self,
        indexes: &[usize],
        name: &str,
        project_rate: &FrameRate,
        edit: ScalarAnimationEdit,
    ) -> Result<Self> {
        let xml = self.xml();
        let scene = xml.root_element();
        let owner = node_at(&xml, indexes)?;
        let authored_rate = scene_rate(scene)?;
        let rate = authored_rate.as_ref().unwrap_or(project_rate);
        let animation = track(owner, name, rate)?;
        let source = self.source();
        let edits = match edit {
            ScalarAnimationEdit::Enable {
                at,
                companion,
                value,
            } => {
                if animation.is_some() {
                    return Ok(self.clone());
                }
                ensure!(at != companion, "a track requires distinct key times");
                let mut times = [at, companion];
                times.sort();
                let [first, last] = times;
                let seed = |time: ExactTime, easing| Key {
                    unit: new_unit(&time, rate, AddressUnit::Frames),
                    state: ScalarKeyframe {
                        time,
                        value,
                        easing,
                    },
                    original: None,
                    stationary: false,
                };
                let first = key_xml(source, &seed(first, Some(Easing::Linear)), rate)?;
                let last = key_xml(source, &seed(last, None), rate)?;
                let inner = format!(
                    "<animate attributeName=\"{}\" fill=\"freeze\">{first}{last}</animate>",
                    escaped(name, true)
                );
                let mut edits = vec![insert_child(source, owner, &inner)?];
                if authored_rate.is_none() {
                    let value = rate.to_string();
                    edits.extend(attributes(
                        source.as_bytes(),
                        scene,
                        &[("frame-rate", Some(&value))],
                    )?);
                }
                edits
            }
            ScalarAnimationEdit::Disable(value) => {
                let Some((track, _)) = animation else {
                    return Ok(self.clone());
                };
                flatten(source, owner, name, track, value)?
            }
            edit => {
                let (track, mut keys) = animation.context("the property has no scalar track")?;
                let index = |keys: &[Key], time: &ExactTime| {
                    keys.binary_search_by(|key| key.state.time.cmp(time))
                };
                let find = |keys: &[Key], time: &ExactTime| {
                    index(keys, time)
                        .ok()
                        .context("there is no key at this exact time")
                };
                match edit {
                    ScalarAnimationEdit::Set { at, value } => match index(&keys, &at) {
                        Ok(index) => keys[index].state.value = value,
                        Err(index) => {
                            let neighbor = if index > 0 {
                                &keys[index - 1]
                            } else {
                                &keys[0]
                            };
                            keys.insert(
                                index,
                                Key {
                                    unit: new_unit(&at, rate, neighbor.unit),
                                    state: ScalarKeyframe {
                                        time: at,
                                        value,
                                        easing: neighbor.state.easing,
                                    },
                                    original: None,
                                    stationary: false,
                                },
                            );
                        }
                    },
                    ScalarAnimationEdit::Move { from, to } => {
                        let from_index = find(&keys, &from)?;
                        if from == to {
                            return Ok(self.clone());
                        }
                        let mut moved = keys.remove(from_index);
                        moved.state.time = to;
                        // An authored frame key must remain an integer frame.
                        address(&moved, rate)?;
                        let destination = index(&keys, &moved.state.time);
                        let index = match destination {
                            Ok(index) => {
                                keys.remove(index);
                                index
                            }
                            Err(index) => index,
                        };
                        moved.stationary = destination.is_err() && index == from_index;
                        keys.insert(index, moved);
                    }
                    ScalarAnimationEdit::Remove(at) => {
                        let index = find(&keys, &at)?;
                        keys.remove(index);
                    }
                    ScalarAnimationEdit::Ease { at, easing } => {
                        let index = find(&keys, &at)?;
                        ensure!(
                            index + 1 < keys.len(),
                            "the last key has no outgoing segment"
                        );
                        easing.check().map_err(anyhow::Error::msg)?;
                        keys[index].state.easing = Some(easing);
                    }
                    ScalarAnimationEdit::Enable { .. } | ScalarAnimationEdit::Disable(_) => {
                        unreachable!()
                    }
                }
                match keys.as_mut_slice() {
                    [only] => flatten(source, owner, name, track, only.state.value)?,
                    [head @ .., last] => {
                        for key in head {
                            key.state.easing = Some(key.state.easing.unwrap_or(Easing::Linear));
                        }
                        last.state.easing = None;
                        replace_keys(source, track, &keys, rate)?
                    }
                    [] => unreachable!("an existing track has at least two keys"),
                }
            }
        };
        if edits.is_empty() {
            return Ok(self.clone());
        }
        let text = String::from_utf8(spliced(source.as_bytes(), edits))?;
        let edited = Self::parse(self.path().to_owned(), text)?;
        edited.validate()?;
        Ok(edited)
    }
}

fn new_unit(time: &ExactTime, rate: &FrameRate, preferred: AddressUnit) -> AddressUnit {
    if (rate * time).is_integer() {
        preferred
    } else {
        AddressUnit::Seconds
    }
}

fn address(key: &Key, rate: &FrameRate) -> Result<(&'static str, String)> {
    Ok(match key.unit {
        AddressUnit::Frames => {
            let frame = &key.state.time * rate;
            ensure!(
                frame.is_integer(),
                "destination falls between authored frames"
            );
            ("frame", frame.to_integer().to_string())
        }
        AddressUnit::Seconds => ("time", format!("{}s", key.state.time)),
    })
}

fn key_xml(source: &str, key: &Key, rate: &FrameRate) -> Result<String> {
    let (address_name, address_value) = address(key, rate)?;
    let value = key.state.value.to_string();
    let (ease, spline) = match key.state.easing {
        None => (None, None),
        Some(Easing::Hold) => (Some("hold"), None),
        Some(Easing::Linear) => (Some("linear"), None),
        Some(Easing::Cubic([a, b, c, d])) => (Some("spline"), Some(format!("{a} {b} {c} {d}"))),
    };
    if let Some(original) = key.original {
        let authored_ease = parse_easing(original, !original.has_unqualified_attribute("ease"))?;
        let updates = [
            (
                address_name,
                (key_time(original, rate)? != key.state.time)
                    .then_some(Some(address_value.as_str())),
            ),
            (
                "value",
                (finite(original.unqualified_attribute("value").unwrap())? != key.state.value)
                    .then_some(Some(value.as_str())),
            ),
            (
                "ease",
                (original.unqualified_attribute("ease") != ease).then_some(ease),
            ),
            (
                "keySplines",
                (key.state.easing
                    != original
                        .has_unqualified_attribute("ease")
                        .then_some(authored_ease))
                .then_some(spline.as_deref()),
            ),
        ];
        let updates: Vec<_> = updates
            .into_iter()
            .filter_map(|(attribute, value)| value.map(|value| (attribute, value)))
            .collect();
        let mut edits = attributes(source.as_bytes(), original, &updates)?;
        let range = original.range();
        for (edit, _) in &mut edits {
            *edit = (edit.start - range.start)..(edit.end - range.start);
        }
        return Ok(String::from_utf8(spliced(source[range].as_bytes(), edits))?);
    }
    let mut element = format!("<key {address_name}=\"{address_value}\" value=\"{value}\"");
    if let Some(ease) = ease {
        element.push_str(&format!(" ease=\"{ease}\""));
    }
    if let Some(spline) = spline {
        element.push_str(&format!(" keySplines=\"{spline}\""));
    }
    element.push_str("/>");
    Ok(element)
}

fn replace_keys(source: &str, track: Node, keys: &[Key], rate: &FrameRate) -> Result<Vec<Splice>> {
    let mut edits = Vec::new();
    let retained: BTreeSet<_> = keys
        .iter()
        .filter_map(Key::stationary)
        .map(|node| node.range().start)
        .collect();
    let nodes = track.children().filter(Node::is_element);
    for original in nodes
        .clone()
        .filter(|node| !retained.contains(&node.range().start))
    {
        edits.push((original.range(), String::new()));
    }
    let mut pending = Vec::new();
    let mut last = None;
    for key in keys {
        let text = key_xml(source, key, rate)?;
        if let Some(original) = key.stationary() {
            let range = original.range();
            let leading = lead(source.as_bytes(), original);
            if !pending.is_empty() {
                edits.push((range.start..range.start, pending.join(leading) + leading));
                pending.clear();
            }
            if source[range.clone()] != text {
                edits.push((range, text));
            }
            last = Some(original);
        } else {
            pending.push(text);
        }
    }
    if !pending.is_empty() {
        let last = last.context("a scalar key edit must leave an existing key in place")?;
        let end = last.range().end;
        let leading = lead(source.as_bytes(), last);
        edits.push((end..end, leading.to_owned() + &pending.join(leading)));
    }
    Ok(edits)
}

fn flatten(source: &str, owner: Node, name: &str, track: Node, value: f64) -> Result<Vec<Splice>> {
    let mut edits = vec![cut(source.as_bytes(), track)];
    let authored = owner.unqualified_attribute(name);
    if authored.map(finite).transpose()? != Some(value) {
        edits.extend(attributes(
            source.as_bytes(),
            owner,
            &[(name, Some(&value.to_string()))],
        )?);
    }
    Ok(edits)
}

fn insert_child(source: &str, owner: Node, child: &str) -> Result<Splice> {
    let range = owner.range();
    let written = &source[range.clone()];
    if written.ends_with("/>") {
        return Ok((
            range.end - 2..range.end,
            format!(">{child}</{}>", owner.tag_name().name()),
        ));
    }
    let close = range.start + written.rfind("</").context("missing closing tag")?;
    let line = source[..close].rfind('\n').map_or(0, |at| at + 1);
    let indent = &source[line..close];
    if indent.chars().all(|ch| ch == ' ' || ch == '\t') {
        let newline = if source[..line].ends_with("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        Ok((line..line, format!("{indent}  {child}{newline}")))
    } else {
        Ok((close..close, child.to_owned()))
    }
}
