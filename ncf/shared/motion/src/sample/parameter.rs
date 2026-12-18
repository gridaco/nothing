//! Parameters, the morphs a host may set.
//!
//! A keyed morph that declares `min` and `max` is a parameter. Its weight is clamped to that
//! range. A host may supply its value over time, which replaces the keyed weight at every
//! instant, a spring's earlier steps included; the range then clamps it.
use super::morph::{character_data, is};
use super::{Result, Sample, Time};
use crate::xml::UnqualifiedAttributes;
use num_traits::Zero;
use roxmltree::{Document, Node};
use std::borrow::Cow;
use std::collections::HashMap;

impl Sample {
    /// Only an explicit child supplies saved inputs. Prior readers reject this
    /// element, whereas they would silently ignore a placement attribute.
    pub fn saved_inputs<'a>(node: Node<'a, '_>) -> Option<&'a str> {
        node.children()
            .find(|n| is(*n, "performance"))?
            .unqualified_attribute("inputs")
    }

    /// A performance belongs to the reference edge. It must not activate
    /// rig-only names in an otherwise ordinary parent scene. Return true
    /// when this check has handled the element for either reader profile.
    pub fn check_performance(node: Node) -> Result<bool> {
        if !is(node, "performance") {
            return Ok(false);
        }
        let Some(owner) = node.parent_element().filter(|p| is(*p, "sequence")) else {
            return Err("expected <performance> directly under <sequence>".into());
        };
        if !owner.unqualified_attribute("href").is_some_and(|href| {
            href.rsplit_once('.')
                .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("nothing"))
        }) {
            return Err("saved inputs require a referenced .nothing sequence".into());
        }
        if owner.children().find(|n| is(*n, "performance")) != Some(node) {
            return Err("expected at most one performance per sequence".into());
        }
        if node
            .attributes()
            .any(|a| a.namespace().is_none() && a.name() != "inputs")
        {
            return Err("unexpected attribute on <performance>".into());
        }
        if node.children().any(|n| n.is_element()) || character_data(node) {
            return Err("expected an empty <performance>".into());
        }
        if node
            .unqualified_attribute("inputs")
            .is_none_or(|raw| raw.split_ascii_whitespace().next().is_none())
        {
            return Err("performance inputs need at least one assignment".into());
        }
        Ok(true)
    }

    /// Bind one reference edge to its immediate source. Validate every saved
    /// assignment, including those currently replaced by a global host value.
    /// Descendants receive the original host list, never this merged list.
    pub fn placement_inputs<'a>(
        source: &Document,
        saved: Option<&str>,
        host: &'a [String],
    ) -> Result<Cow<'a, [String]>> {
        let Some(raw) = saved else {
            return Ok(Cow::Borrowed(host));
        };
        let mut local: Vec<_> = raw.split_ascii_whitespace().map(str::to_owned).collect();
        let rate = source
            .root_element()
            .unqualified_attribute("frame-rate")
            .map(super::rate)
            .transpose()?;
        super::action::delays(source, &Sample::base(rate.clone()), &local)
            .map_err(|error| format!("saved inputs: {error}"))?;
        let parameters = local
            .iter()
            .filter(|s| super::action::delay(s).is_none())
            .cloned()
            .collect::<Vec<_>>();
        host_values(source, &parameters, rate, true)
            .map_err(|error| format!("saved inputs: {error}"))?;
        if !host.is_empty() {
            fn id(set: &str) -> Option<&str> {
                set.split_once('=').map(|(id, _)| id)
            }
            local.retain(|set| !host.iter().any(|value| id(value) == id(set)));
            local.extend_from_slice(host);
        }
        Ok(Cow::Owned(local))
    }
}

/// A host's values for one parameter: (seconds, value) in increasing time, linear between,
/// held before the first and after the last.
pub(crate) type Track = Vec<(Time, f64)>;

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
                    let t = clock.placement_time(at).map_err(|_| {
                        format!("parameter input {set:?}: invalid time \"{at}\"; write 12f or 0.5s")
                    })?;
                    (value, t)
                }
                None if values.contains(',') => {
                    return Err(format!(
                        "parameter input {set:?}: each of several values needs @TIME"
                    ));
                }
                None => (item, Time::zero()),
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

/// Distinct keys can round to the same floating-point second. Only the
/// fraction within the selected interval may lose precision.
fn value_at(track: &Track, t: &Time) -> Result<f64> {
    let right = track.partition_point(|(at, _)| at <= t);
    if right == 0 {
        return Ok(track[0].1);
    }
    let (start, from) = &track[right - 1];
    if right == track.len() || t == start {
        return Ok(*from);
    }
    let (end, to) = &track[right];
    let u = super::interval_fraction(t, start, end)
        .ok_or("parameter interval fraction cannot be represented")?;
    Ok(super::lerp(*from, *to, u))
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
            (Some(time), Some(track)) => value_at(track, time)?,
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
    use crate::seconds;

    #[test]
    fn a_host_track_is_linear_between_values_and_held_outside() {
        let t = |s| seconds(s).unwrap();
        let track = vec![(t("0s"), 0.0), (t("1s"), 1.0), (t("2s"), -1.0)];
        for (at, expected) in [
            ("-1s", 0.),
            ("0.5s", 0.5),
            ("1s", 1.),
            ("1.5s", 0.),
            ("9s", -1.),
        ] {
            assert_eq!(value_at(&track, &t(at)).unwrap(), expected);
        }
        assert_eq!(value_at(&vec![(t("0s"), 0.3)], &t("5s")).unwrap(), 0.3);
    }

    #[test]
    fn only_the_direct_child_owns_performance_inputs() {
        let xml = r#"<scene xmlns:p="urn:nothing:trial:performance">
            <sequence href="actor.nothing" p:inputs="old" inputs="host" order="opaque"/>
            <sequence href="actor.nothing" inputs="other">
                <performance p:inputs="host" inputs="cue=1"/>
            </sequence>
        </scene>"#;
        let doc = Document::parse(xml).unwrap();
        assert!(!crate::uses_rig(&doc));
        crate::validate(&doc).unwrap();
        let edges = doc.descendants().filter(|n| is(*n, "sequence"));
        assert_eq!(
            edges.map(Sample::saved_inputs).collect::<Vec<_>>(),
            [None, Some("cue=1")]
        );
        for bad in [
            r#"<performance inputs="cue=0"/><performance inputs="cue=1"/>"#,
            r#"<performance p:inputs="cue=1"/>"#,
            r#"<performance inputs="cue=0" value="1"/>"#,
            r#"<performance inputs="cue=0">no</performance>"#,
        ] {
            let source = xml.replace(r#"<performance p:inputs="host" inputs="cue=1"/>"#, bad);
            let invalid = Document::parse(&source).unwrap();
            assert!(
                crate::validate(&invalid)
                    .unwrap_err()
                    .contains("<performance>")
            );
        }
    }

    #[test]
    fn only_a_placement_can_delay_an_immediate_action() {
        let doc = Document::parse(
            r#"<scene frame-rate="24">
            <action id="jump" dur="8f"><play begin="0f"/></action>
            <group><morph id="jump" min="0" max="1"/></group>
        </scene>"#,
        )
        .unwrap();
        let saved = |values| Sample::placement_inputs(&doc, Some(values), &[]);
        assert!(saved("jump.delay=1/4s jump=0.5").is_ok());
        for invalid in [
            "other.delay=6f",
            "jump.delay=0f jump.delay=6f",
            "jump.delay=-1f",
            "jump.delay=1",
            "jump.delay=1@0f,2@1f",
        ] {
            assert!(saved(invalid).is_err(), "{invalid}");
        }
        assert!(Sample::new(&doc, None, &["jump.delay=6f".into()]).is_err());
    }

    #[test]
    fn host_values_name_parameters() {
        let doc = Document::parse(
            r#"<scene frame-rate="24"><group><morph id="p" min="-1" max="1"/><morph id="k"/></group></scene>"#,
        )
        .unwrap();
        let rate = Some(Time::from_integer(24.into()));
        let set = |s: &str| host_values(&doc, &[s.to_owned()], rate.clone(), true);
        assert_eq!(set("p=0.5").unwrap()["p"], [(Time::zero(), 0.5)]);
        assert_eq!(
            set("p=0@0f,1@12f").unwrap()["p"],
            [(Time::zero(), 0.0), (seconds("1/2s").unwrap(), 1.0)]
        );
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
