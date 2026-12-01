//! Project the same authored transform edits used on release into the renderer's
//! pose fields. The source representation is read once when the gesture begins.

use crate::{
    model::{Easing, Edit, Key, PropertyId, Value},
    project::transform_patch::LayerPose,
    render::channels::{ScalarKey, Timing},
};
use anyhow::{Result, bail, ensure};
use n4_format::xml::authored::{key_offset, keyed_value, written_number};
use serde_json::Value as Json;

pub(super) struct PoseSource {
    baseline: LayerPose,
    /// Position channels in XML are offsets from the unrounded base attribute.
    position: [f64; 2],
    has_pivot: bool,
    channels: Json,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Address;
    use n4_format::xml;

    #[test]
    fn tentative_and_authored_transform_fields_match() -> Result<()> {
        let node = Address::place(&[0]);
        let set = |property, value| Edit::Set {
            node: node.clone(),
            property,
            value,
        };
        let keys = |property, keys| Edit::Keys {
            node: node.clone(),
            property,
            keys,
        };
        let mark = |frame, value, easing| Key {
            frame,
            value,
            easing,
        };
        let check = |xml: &str, edits: Vec<Edit>| -> Result<()> {
            let accepted = xml::decode(xml.as_bytes())?;
            let layer = &accepted["graphics"][0];
            let source = PoseSource::new(LayerPose::from_authored(layer)?, layer);
            let pose = source.pose(&edits)?;
            let saved = xml::authored::apply(xml.as_bytes(), &edits)?;
            let expected = xml::decode(&saved)?;
            assert_eq!(pose, LayerPose::from_authored(&expected["graphics"][0])?);
            let written = xml::authored::read(&saved)?;
            for edit in &edits {
                if let Edit::Keys { property, keys, .. } = edit {
                    let value = written.layers[0].stated(*property).unwrap();
                    for key in keys {
                        assert_eq!(Some(source.value_of_key(key)), value.at(key.frame));
                    }
                }
            }
            Ok(())
        };
        check(
            r##"<sequence><rect width="10" height="12" fill="#ffffff" position="0.25 0"/></sequence>"##,
            vec![set(PropertyId::Position, Value::Pair([-23., 14.]))],
        )?;
        check(
            r##"<sequence><rect width="10" height="12" fill="#ffffff" pivot="0 0"/></sequence>"##,
            vec![
                set(PropertyId::Position, Value::Pair([-3.15, 5.])),
                set(PropertyId::Rotation, Value::Number(721.5)),
                set(PropertyId::Skew, Value::Number(-12.5)),
                set(PropertyId::Scale, Value::Pair([-0.25, 2.5])),
            ],
        )?;
        check(
            r##"<sequence><rect width="10" height="12" fill="#ffffff" position="-3.51452 5.25">
                <animate attributeName="translate-x"><key frame="0" value="0.000012"/><key frame="6" value="1.5"/></animate>
                <animate attributeName="rotation"><key frame="0" value="23.25001"/><key frame="6" value="175"/></animate>
              </rect></sequence>"##,
            vec![
                keys(
                    PropertyId::Position,
                    vec![
                        mark(0, Value::Pair([-3.5145, 5.25]), Easing::Linear),
                        mark(
                            3,
                            Value::Pair([7.15, 11.]),
                            Easing::Cubic([0.2, 0.3, 0.8, 0.6]),
                        ),
                        mark(6, Value::Pair([-2.0145, 5.25]), Easing::Hold),
                    ],
                ),
                keys(
                    PropertyId::Rotation,
                    vec![
                        mark(0, Value::Number(23.25), Easing::Linear),
                        mark(3, Value::Number(95.5), Easing::Hold),
                        mark(6, Value::Number(175.), Easing::Linear),
                    ],
                ),
            ],
        )?;
        // The offset rounds to 19.01, so the authored readout after writing
        // is -0.9899 instead of the input key's -0.99.
        check(
            r##"<sequence><rect width="10" height="12" fill="#ffffff" position="-19.99995 0">
                <animate attributeName="translate-x"><key frame="0" value="0"/></animate>
              </rect></sequence>"##,
            vec![keys(
                PropertyId::Position,
                vec![mark(0, Value::Pair([-0.99, 0.]), Easing::Linear)],
            )],
        )?;
        Ok(())
    }
}

impl PoseSource {
    pub fn new(baseline: LayerPose, authored: &Json) -> Self {
        let number = |value: &Json, axis| value[axis].as_f64().unwrap_or_default();
        Self {
            baseline,
            position: std::array::from_fn(|axis| {
                number(&authored["position"], axis)
                    + number(&authored["transform"]["translate"], axis)
            }),
            has_pivot: authored["transform"].get("pivot").is_some(),
            channels: authored["channels"].clone(),
        }
    }

    pub fn pose(&self, edits: &[Edit]) -> Result<LayerPose> {
        let mut pose = self.baseline.clone();
        for edit in edits {
            match edit {
                Edit::Set {
                    property, value, ..
                } => {
                    let transform = pose.transform.get_or_insert_default();
                    match (property, value) {
                        (PropertyId::Position, Value::Pair(point)) => {
                            let whole = point.map(f64::floor);
                            ensure!(
                                whole.iter().all(|v| v.abs() <= f64::from(i32::MAX)),
                                "position is out of range"
                            );
                            pose.position = whole.map(|value| value as i32);
                            transform.translate =
                                std::array::from_fn(|axis| (point[axis] - whole[axis]) as f32);
                        }
                        (PropertyId::Rotation, Value::Number(value)) => {
                            transform.rotation_degrees = Some(*value as f32);
                        }
                        (PropertyId::Skew, Value::Number(value)) => {
                            transform.skew_degrees = Some(*value as f32);
                        }
                        (PropertyId::Scale, Value::Pair([x, y])) => {
                            let uniform = x == y;
                            transform.scale = uniform.then_some(*x as f32);
                            transform.scale_x = (!uniform).then_some(*x as f32);
                            transform.scale_y = (!uniform).then_some(*y as f32);
                        }
                        _ => bail!("unsupported transform value"),
                    }
                }
                Edit::Keys { property, keys, .. } => {
                    let channels = pose.channels.get_or_insert_default();
                    match property {
                        PropertyId::Position => {
                            for (axis, (name, track)) in
                                [("x", &mut channels.x), ("y", &mut channels.y)]
                                    .into_iter()
                                    .enumerate()
                            {
                                let next = self.keys(name, keys, self.position[axis], |key| {
                                    let Value::Pair(point) = key.value else {
                                        unreachable!("position edits contain pairs")
                                    };
                                    point[axis]
                                })?;
                                if track.is_some()
                                    || next.iter().any(|key| f32::from(key.value) != 0.)
                                {
                                    *track = Some(next);
                                }
                            }
                        }
                        PropertyId::Rotation => {
                            channels.rotation = Some(self.keys("rotation", keys, 0., |key| {
                                let Value::Number(angle) = key.value else {
                                    unreachable!("rotation edits contain angles")
                                };
                                angle
                            })?);
                        }
                        _ => bail!("unsupported keyed transform value"),
                    }
                }
                _ => bail!("unsupported transform edit"),
            }
        }
        if let Some(transform) = pose.transform {
            transform.validate(pose.channels.as_ref(), &[])?;
            if !self.has_pivot && transform == Default::default() {
                pose.transform = None;
            }
        }
        Ok(pose)
    }

    /// Sample the authored value at the key inserted by the gesture. A keyed
    /// position passes through the same relative offset as the painted pose.
    pub fn value_of_key(&self, key: &Key) -> Value {
        let sample = |channel, base, value| {
            let keys = self.track(channel);
            let frame = Some(u64::from(key.frame));
            let previous = keys
                .binary_search_by_key(&frame, |old| old["frame"].as_u64())
                .ok()
                .and_then(|index| keys[index]["value"].as_f64());
            keyed_value(base, key_offset(base, value, previous))
        };
        match key.value {
            Value::Pair([x, y]) => Value::Pair([
                sample("x", self.position[0], x),
                sample("y", self.position[1], y),
            ]),
            Value::Number(angle) => Value::Number(sample("rotation", 0., angle)),
            _ => unreachable!("transform keys hold a position or rotation"),
        }
    }

    fn track(&self, channel: &str) -> &[Json] {
        self.channels[channel]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    fn keys(
        &self,
        channel: &str,
        keys: &[Key],
        base: f64,
        value: impl Fn(&Key) -> f64,
    ) -> Result<Vec<ScalarKey>> {
        let mut existing = self.track(channel).iter().peekable();
        keys.iter()
            .map(|key| {
                let frame = u64::from(key.frame);
                while existing
                    .peek()
                    .is_some_and(|old| old["frame"].as_u64() < Some(frame))
                {
                    existing.next();
                }
                let previous = existing
                    .peek()
                    .filter(|old| old["frame"].as_u64() == Some(frame));
                let offset = key_offset(
                    base,
                    value(key),
                    previous.and_then(|old| old["value"].as_f64()),
                );
                let ease = match key.easing {
                    Easing::Linear => Timing::Linear,
                    Easing::Hold => Timing::Hold,
                    Easing::Cubic(points) => {
                        let unchanged = previous
                            .and_then(|old| old["ease"]["cubic"].as_array())
                            .is_some_and(|old| {
                                old.iter()
                                    .zip(points)
                                    .all(|(old, point)| old.as_f64() == Some(point))
                            });
                        let [x1, y1, x2, y2] = if unchanged {
                            points
                        } else {
                            points.map(written_number)
                        };
                        Timing::Cubic([
                            (x1 as f32).try_into()?,
                            (y1 as f32).try_into()?,
                            (x2 as f32).try_into()?,
                            (y2 as f32).try_into()?,
                        ])
                    }
                };
                Ok(ScalarKey {
                    frame: key.frame,
                    value: (offset as f32).try_into()?,
                    ease,
                })
            })
            .collect()
    }
}
