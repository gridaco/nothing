//! Action clocks for owner-local tracks. An action changes the
//! time at which a track reads its keys, never the clock driving physics.
use super::morph::{character_data, is};
use super::{Result, Sample, Time, integer, ratio};
use crate::{UnqualifiedAttributes, diagnostic, skin, tag};
use num_traits::{Signed, ToPrimitive, Zero};
use roxmltree::{Document, Node, NodeId};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Debug)]
struct Play {
    begin: Time,
    end: Time,
    rate: Time,
    freeze: bool,
    fade_in: Time,
    fade_out: Time,
}

/// One named scope, shared by all the tracks that use it.
#[derive(Debug)]
pub struct Action {
    duration: Time,
    plays: Vec<Play>,
}

pub(super) fn read_fill(node: Node) -> Result<bool> {
    match node.unqualified_attribute("fill").unwrap_or("remove") {
        "remove" => Ok(false),
        "freeze" => Ok(true),
        _ => Err("fill must be remove or freeze".into()),
    }
}

pub(super) fn repeats(node: Node) -> Result<num_bigint::BigInt> {
    let value = integer(node.unqualified_attribute("repeatCount").unwrap_or("1"))?;
    if value.is_positive() {
        Ok(value)
    } else {
        Err("repeatCount must be positive".into())
    }
}

fn check(node: Node, owner: &str, allowed: &[&str]) -> Result<()> {
    if !node.parent_element().is_some_and(|p| is(p, owner)) {
        return Err(format!("expected <{}> directly under <{owner}>", tag(node)));
    }
    for a in node.attributes().filter(|a| a.namespace().is_none()) {
        if !allowed.contains(&a.name()) {
            return Err(format!("unexpected {} attribute {:?}", tag(node), a.name()));
        }
    }
    if character_data(node)
        || node
            .children()
            .any(|n| n.is_element() && !(is(node, "action") && is(n, "play")))
    {
        return Err(format!("unexpected content in <{}>", tag(node)));
    }
    Ok(())
}

impl Play {
    fn read(node: Node, base: &Sample, duration: &Time) -> Result<Self> {
        check_declaration(node)?;
        let begin =
            base.placement_time(node.unqualified_attribute("begin").ok_or("missing begin")?)?;
        let rate = ratio(node.unqualified_attribute("rate").unwrap_or("1"))?;
        if !rate.is_positive() {
            return Err("play rate must be positive".into());
        }
        let end = &begin + duration * repeats(node)? / &rate;
        let freeze = read_fill(node)?;
        let fade = |name| -> Result<Time> {
            let Some(raw) = node.unqualified_attribute(name) else {
                return Ok(Time::zero());
            };
            let span = base.placement_time(raw)?;
            if span.is_negative() {
                return Err(format!("{name} must be nonnegative"));
            }
            Ok(span)
        };
        let fade_in = fade("fade-in")?;
        let fade_out = fade("fade-out")?;
        if &fade_in + &fade_out > &end - &begin {
            return Err("play fades must fit inside the scaled playing time".into());
        }
        if freeze && !fade_out.is_zero() {
            return Err("a frozen play cannot fade out".into());
        }
        Ok(Self {
            begin,
            end,
            rate,
            freeze,
            fade_in,
            fade_out,
        })
    }

    // The envelope is measured on the source scene clock, once over all
    // repeats. Only the interpolation fraction uses floating point.
    fn weight(&self, time: &Time) -> f64 {
        let fraction = if self.fade_in.is_positive() && time < &(&self.begin + &self.fade_in) {
            (time - &self.begin) / &self.fade_in
        } else if self.fade_out.is_positive() && time > &(&self.end - &self.fade_out) {
            (&self.end - time) / &self.fade_out
        } else {
            return 1.0;
        };
        fraction.to_f64().expect("fade fraction in [0, 1]")
    }
}

impl Action {
    fn read(node: Node, base: &Sample) -> Result<Self> {
        let parse = || -> Result<Time> {
            check_declaration(node)?;
            if base.rate.is_none() {
                return Err("an action needs a scene frame-rate".into());
            }
            if !skin::valid_id(node.unqualified_attribute("id").unwrap_or("")) {
                return Err("expected a nonempty action id using letters, digits, _ or -".into());
            }
            let dur =
                base.placement_time(node.unqualified_attribute("dur").ok_or("missing dur")?)?;
            if !dur.is_positive() {
                return Err("action duration must be positive".into());
            }
            if !node.children().any(|n| is(n, "play")) {
                return Err("an action needs at least one play".into());
            }
            Ok(dur)
        };
        let duration = parse().map_err(|e| diagnostic(node, &e, "Base"))?;
        let plays = node
            .children()
            .filter(|n| is(*n, "play"))
            .map(|n| Play::read(n, base, &duration).map_err(|e| diagnostic(n, &e, "Base")))
            .collect::<Result<_>>()?;
        Ok(Self { duration, plays })
    }

    fn check_track(&self, track: Node, base: &Sample) -> Result<()> {
        if track
            .parent_element()
            .and_then(super::corrective::reader_timeline)
            .is_some()
            || track.ancestors().any(|n| is(n, "plane"))
        {
            return Err("an action track must use the scene timeline in 2D".into());
        }
        if matches!(
            track.unqualified_attribute("attributeName"),
            Some("gain" | "mute")
        ) {
            return Err("an action cannot change audio".into());
        }
        if track.parent_element().is_none_or(|owner| {
            !matches!(
                tag(owner),
                "group" | "shape" | "morph" | "mesh" | "warp" | "ik" | "follow" | "aim"
            )
        }) {
            return Err("action tracks need a 2D drawing or rig control".into());
        }
        let mut keys = track.children().filter(|n| is(*n, "key"));
        let first = base.key_time(keys.next().ok_or("missing first action key")?)?;
        let last = base.key_time(keys.next_back().ok_or("missing last action key")?)?;
        if first.is_negative()
            || first >= last
            || &first + (&last - &first) * repeats(track)? > self.duration
        {
            return Err("action keys and their repeats must fit inside the duration".into());
        }
        Ok(())
    }

    /// The native format reader can sample one property without preparing a rig.
    pub fn for_track(track: Node, rate: &Time) -> Result<Option<Self>> {
        let Some(id) = track.unqualified_attribute("action") else {
            return Ok(None);
        };
        let mut defs = track
            .document()
            .root_element()
            .children()
            .filter(|n| is(*n, "action"))
            .peekable();
        if defs.peek().is_none() {
            return Ok(None);
        }
        let node = defs
            .find(|n| n.unqualified_attribute("id") == Some(id))
            .ok_or_else(|| format!("unknown action {id:?}"))?;
        let base = Sample::base(Some(rate.clone()));
        let action = Self::read(node, &base)?;
        action.check_track(track, &base)?;
        Ok(Some(action))
    }

    /// Transform and control channels can ease in or out. Pose drawings
    /// selected by held opacity keys must still switch as one unit.
    pub fn fades(track: Node) -> bool {
        match track.unqualified_attribute("attributeName") {
            Some(
                "translate-x" | "translate-y" | "rotate" | "scale-x" | "scale-y" | "pivot-x"
                | "pivot-y" | "skew-x" | "x" | "y" | "weight" | "mix",
            ) => true,
            Some("opacity") => track
                .children()
                .filter(|n| is(*n, "key"))
                .any(|k| matches!(k.unqualified_attribute("ease"), Some("linear" | "spline"))),
            _ => false,
        }
    }

    pub fn end(&self) -> &Time {
        self.plays
            .iter()
            .map(|p| &p.end)
            .max()
            .expect("checked nonempty action")
    }

    /// Each play contributes against the lower layers at the same instant.
    /// A missing or released local track contributes nothing.
    pub fn samples<'a>(
        &'a self,
        t: &'a Time,
        first: &'a Time,
        end: &'a Time,
        freeze: bool,
        fade: bool,
    ) -> impl Iterator<Item = (Time, Time, f64)> + 'a {
        self.plays.iter().filter_map(move |play| {
            if t < &play.begin {
                return None;
            }
            let local = if t >= &play.end {
                if !play.freeze {
                    return None;
                }
                self.duration.clone()
            } else {
                ((t - &play.begin) * &play.rate) % &self.duration
            };
            if &local < first || (!freeze && &local >= end) {
                return None;
            }
            let weight = if fade { play.weight(t) } else { 1.0 };
            Some((local, &play.begin + first / &play.rate, weight))
        })
    }
}

/// A delay is local to one reference edge. A dot cannot occur in an
/// authored parameter ID. Unscoped host input still names parameters only.
pub(super) fn delay(set: &str) -> Option<(&str, &str)> {
    let (name, value) = set.split_once('=')?;
    Some((name.strip_suffix(".delay")?, value))
}

pub(super) fn delays<'a>(
    doc: &Document,
    base: &Sample,
    sets: &'a [String],
) -> Result<HashMap<&'a str, Time>> {
    let mut result = HashMap::new();
    for (id, value) in sets.iter().filter_map(|set| delay(set)) {
        if !doc
            .root_element()
            .children()
            .any(|n| is(n, "action") && n.unqualified_attribute("id") == Some(id))
        {
            return Err(format!("unknown action {id:?} for delay"));
        }
        let time = base.placement_time(value)?;
        if time.is_negative() {
            return Err("an action delay cannot be negative".into());
        }
        if result.insert(id, time).is_some() {
            return Err(format!("duplicate delay for action {id:?}"));
        }
    }
    Ok(result)
}

/// A bare action attribute stays host metadata in documents without declarations.
pub(crate) fn prepare(
    doc: &Document,
    base: &Sample,
    sets: &[String],
) -> Result<HashMap<NodeId, Rc<Action>>> {
    let delays = delays(doc, base, sets)?;
    let mut defs = HashMap::new();
    let mut bindings = HashMap::new();
    for node in doc.root_element().children().filter(|n| is(*n, "action")) {
        let mut action = Action::read(node, base)?;
        let id = node.unqualified_attribute("id").unwrap();
        if let Some(delay) = delays.get(id) {
            for play in &mut action.plays {
                play.begin += delay;
                play.end += delay;
            }
        }
        if defs.insert(id, Rc::new(action)).is_some() {
            return Err(diagnostic(
                node,
                &format!("duplicate action {id:?}"),
                "Base",
            ));
        }
    }
    if !defs.is_empty() {
        for track in doc.descendants().filter(|n| is(*n, "animate")) {
            let Some(id) = track.unqualified_attribute("action") else {
                continue;
            };
            let action = defs
                .get(id)
                .ok_or_else(|| diagnostic(track, &format!("unknown action {id:?}"), "Base"))?;
            action
                .check_track(track, base)
                .map_err(|e| diagnostic(track, &e, "Base"))?;
            bindings.insert(track.id(), Rc::clone(action));
        }
    }
    Ok(bindings)
}

/// Checked by each reader even for misplacements outside a declaration.
pub(crate) fn check_declaration(node: Node) -> Result<()> {
    if is(node, "action") {
        check(node, "scene", &["id", "dur"])
    } else {
        check(
            node,
            "action",
            &[
                "begin",
                "rate",
                "repeatCount",
                "fill",
                "fade-in",
                "fade-out",
            ],
        )
    }
}

/// Resolve competing contributions in activation order, even if the higher
/// layer precedes its base in the source. The ordinary case (no partial
/// contribution) needs no allocation. Equal starts preserve declaration order.
pub struct Layers<T> {
    lower: T,
    priority: Option<Time>,
    partial: Vec<(Time, f64, T)>,
}

impl<T> Layers<T> {
    pub fn new(base: T) -> Self {
        Self {
            lower: base,
            priority: None,
            partial: Vec::new(),
        }
    }

    pub fn covered(&self, start: &Time) -> bool {
        self.priority.as_ref().is_some_and(|p| start < p)
    }

    pub fn put(&mut self, start: &Time, value: T, weight: f64) {
        if weight == 0.0 || self.covered(start) {
            return;
        }
        if weight == 1.0 {
            self.partial.retain(|(p, _, _)| p > start);
            self.priority = Some(start.clone());
            self.lower = value;
        } else {
            self.partial.push((start.clone(), weight, value));
        }
    }

    pub fn finish<E>(
        mut self,
        blend: impl Fn(&T, &T, f64) -> std::result::Result<T, E>,
    ) -> std::result::Result<T, E> {
        self.partial.sort_by(|a, b| a.0.cmp(&b.0));
        for (_, weight, value) in self.partial {
            self.lower = blend(&self.lower, &value, weight)?;
        }
        Ok(self.lower)
    }
}
