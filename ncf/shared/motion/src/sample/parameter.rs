//! Parameters, the morphs a host may set.
//!
//! A keyed morph that declares `min` and `max` is a parameter. Its weight is clamped to that
//! range. A host may supply its value over time, which replaces the keyed weight at every
//! instant, a spring's earlier steps included; the range then clamps it.
use super::morph::is;
use super::{Result, Sample, Time};
use crate::xml::UnqualifiedAttributes;
use num_traits::ToPrimitive;
use roxmltree::{Document, Node};
use std::collections::HashMap;

/// A host's values for one parameter: (seconds, value) in increasing time, linear between,
/// held before the first and after the last.
pub(crate) type Track = Vec<(f64, f64)>;

/// The host's values for parameters, by morph ID.
pub(crate) type Inputs = HashMap<String, Track>;

fn finite(raw: &str) -> Option<f64> {
    raw.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// A parameter's range, if the morph declares one.
pub(super) fn range(morph: Node) -> Option<(f64, f64)> {
    Some((
        finite(morph.unqualified_attribute("min")?)?,
        finite(morph.unqualified_attribute("max")?)?,
    ))
}

/// Document checks of a morph's range, after its other checks.
pub(super) fn check(morph: Node) -> std::result::Result<(), String> {
    let (min, max) = (
        morph.unqualified_attribute("min"),
        morph.unqualified_attribute("max"),
    );
    if min.is_none() && max.is_none() {
        return Ok(());
    }
    let (Some(min), Some(max)) = (min, max) else {
        return Err("a parameter declares both min and max".into());
    };
    let number = |name: &str, raw: &str| {
        finite(raw).ok_or_else(|| format!("invalid {name} \"{raw}\"; a bound is a finite number"))
    };
    let (low, high) = (number("min", min)?, number("max", max)?);
    if low >= high {
        return Err("min must be less than max".into());
    }
    if super::corrective::source(morph).is_some() {
        return Err("a driven or combined morph is not a parameter".into());
    }
    if let Some(raw) = morph.unqualified_attribute("weight")
        && let Some(w) = finite(raw)
        && !(low..=high).contains(&w)
    {
        return Err(format!("weight {raw} is outside min {min} and max {max}"));
    }
    Ok(())
}

/// Parse host values against a document. A value names a parameter of the root document;
/// a nested document takes the values for its own parameters and ignores the rest.
pub(crate) fn host_values(
    doc: &Document,
    sets: &[String],
    rate: Option<Time>,
    root_document: bool,
) -> Result<Inputs> {
    let mut inputs = Inputs::new();
    let clock = Sample::base(rate);
    for set in sets {
        let (id, values) = set
            .split_once('=')
            .ok_or_else(|| format!("parameter input {set:?}: expected ID=VALUE"))?;
        let parameter = doc.descendants().find(|n| {
            is(*n, "morph") && n.unqualified_attribute("id") == Some(id) && range(*n).is_some()
        });
        if let Some(morph) = parameter
            && super::physics::writer(morph).is_some()
        {
            // Bounds on a spring output only clamp the result. A placement
            // can reuse a root control's ID without exposing that control.
            if !root_document {
                continue;
            }
            return Err(format!(
                "parameter input {set:?}: parameter \"{id}\" is written by a spring"
            ));
        }
        if parameter.is_none() {
            if root_document {
                return Err(format!(
                    "parameter input {set:?}: no parameter has id \"{id}\"; a parameter is a keyed morph with min and max"
                ));
            }
            continue;
        }
        let mut track = Track::new();
        for item in values.split(',') {
            let (value, at) = match item.split_once('@') {
                Some((value, at)) => {
                    let t = clock
                        .placement_time(at)
                        .ok()
                        .and_then(|t| t.to_f64())
                        .ok_or_else(|| {
                            format!(
                                "parameter input {set:?}: invalid time \"{at}\"; write 12f or 0.5s"
                            )
                        })?;
                    (value, t)
                }
                None if values.contains(',') => {
                    return Err(format!(
                        "parameter input {set:?}: each of several values needs @TIME"
                    ));
                }
                None => (item, 0.0),
            };
            let value = finite(value)
                .ok_or_else(|| format!("parameter input {set:?}: invalid value \"{value}\""))?;
            if track.last().is_some_and(|(t, _)| *t >= at) {
                return Err(format!(
                    "parameter input {set:?}: times must strictly increase"
                ));
            }
            track.push((at, value));
        }
        if inputs.insert(id.to_owned(), track).is_some() {
            return Err(format!("parameter \"{id}\" is set twice"));
        }
    }
    Ok(inputs)
}

/// A host track's value at `t` seconds.
fn value_at(track: &Track, t: f64) -> f64 {
    let (first, last) = (track[0], track[track.len() - 1]);
    if t <= first.0 {
        return first.1;
    }
    if t >= last.0 {
        return last.1;
    }
    let i = track.iter().position(|(at, _)| *at > t).unwrap();
    let ((t0, v0), (t1, v1)) = (track[i - 1], track[i]);
    v0 + (v1 - v0) * (t - t0) / (t1 - t0)
}

impl Sample {
    /// The weight of a morph with no drive or combine: the host's value for a parameter the
    /// host sets, otherwise its keyed weight, clamped to a parameter's range.
    pub(super) fn keyed_weight(&self, morph: Node) -> Result<f64> {
        // A morph a spring writes has no keys and no weight of its own.
        let writer = if let Some(memo) = &self.springs.memo {
            morph
                .unqualified_attribute("id")
                .and_then(|id| memo.writers.get(id))
                .and_then(|&(node, index)| Some((morph.document().get_node(node)?, index)))
        } else if !morph.has_unqualified_attribute("weight")
            && !morph.children().any(|n| is(n, "animate"))
        {
            super::physics::writer(morph)
        } else {
            None
        };
        if let Some((spring, index)) = writer {
            let weight = self.written_weight(spring, index)?;
            return Ok(match range(morph) {
                Some((low, high)) => weight.clamp(low, high),
                None => weight,
            });
        }
        if let Some((memo, step)) = self.replay() {
            return memo
                .step_weights
                .read(morph, step, || self.input_weight(morph));
        }
        self.input_weight(morph)
    }

    fn input_weight(&self, morph: Node) -> Result<f64> {
        let host = morph
            .unqualified_attribute("id")
            .and_then(|id| self.springs.inputs.get(id));
        // Base reads the authored weight. A host can override it at time
        // zero, which is a distinct, timed sample.
        let weight = match (&self.time, host) {
            (Some(time), Some(track)) => value_at(track, time.to_f64().unwrap_or(0.0)),
            _ => self.scalar(morph, "weight", Some(0.0))?,
        };
        Ok(match range(morph) {
            Some((low, high)) => weight.clamp(low, high),
            None => weight,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_host_track_is_linear_between_values_and_held_outside() {
        let track = vec![(0.0, 0.0), (1.0, 1.0), (2.0, -1.0)];
        assert_eq!(value_at(&track, -1.0), 0.0);
        assert_eq!(value_at(&track, 0.5), 0.5);
        assert_eq!(value_at(&track, 1.5), 0.0);
        assert_eq!(value_at(&track, 9.0), -1.0);
        assert_eq!(value_at(&vec![(0.0, 0.3)], 5.0), 0.3);
    }

    #[test]
    fn host_values_name_parameters() {
        let doc = Document::parse(
            r#"<scene frame-rate="24"><group><morph id="p" min="-1" max="1"/><morph id="k"/></group></scene>"#,
        )
        .unwrap();
        let rate = Some(Time::from_integer(24.into()));
        let set = |s: &str| host_values(&doc, &[s.to_owned()], rate.clone(), true);
        assert_eq!(set("p=0.5").unwrap()["p"], [(0.0, 0.5)]);
        assert_eq!(set("p=0@0f,1@12f").unwrap()["p"], [(0.0, 0.0), (0.5, 1.0)]);
        assert!(
            set("k=1")
                .unwrap_err()
                .contains("no parameter has id \"k\"")
        );
        assert!(
            set("p=1@12f,0@6f")
                .unwrap_err()
                .contains("strictly increase")
        );
        assert!(set("p=1,0").unwrap_err().contains("needs @TIME"));
    }
}
