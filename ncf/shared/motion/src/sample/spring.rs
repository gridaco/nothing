//! Springs: a `spring` makes a chain of bone groups lag the motion that carries them.
//! [Springs](../../../../spec/springs.md)
//!
//! The document is checked once, with the shape-key checks. At a sample a spring bone's
//! `rotate` is its kinematic value, after keys and IK chains, plus σ·φ. φ comes from a damped
//! oscillator stepped by semi-implicit Euler on steps of h = 1/240 s of the bone's timeline,
//! from the last start at or before the step. Its inputs at each step are the bone's pivot and
//! world angle in the timeline's root, read from stages 1 and 2 at the step's instant, with every
//! spring bone among its ancestors already turned in that step. A sample between steps blends
//! the two steps around it.
//!
//! Samples of one document with the same host inputs share each run's cached states.
//! A cold sample replays every step from the start. A cached sample reads the same states,
//! so seeking gives what playing gives.
use super::corrective::{declaration, named_group};
use super::morph::{INSTANT, Refusal, character_data, is, position, refusal, tag};
use super::{Result, Sample, Time, at};
use crate::skin::{number, on_timeline};
use crate::xml::UnqualifiedAttributes;
use kurbo::{Affine, Point, Vec2};
use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive};
use roxmltree::{Node, NodeId};
use std::cell::RefCell;
use std::collections::HashMap;
use std::f64::consts::PI;
use std::rc::Rc;

/// Steps per second. A step is h = 1/240 s, a constant of the format.
pub(super) const STEPS: i64 = 240;
pub(super) const H: f64 = 1.0 / STEPS as f64;

/// Stands for the sample that reads a step, in a refusal raised while stepping. The sample that
/// started the replay replaces it with [`INSTANT`], so nested steps keep their own step names.
pub(super) const READER: &str = "\u{3}";

/// Track node, source offset, document length and sampled value type.
type TrackKey = (NodeId, usize, usize, &'static str);

/// Spring states shared by every sample of one document, and how a sample reads springs.
#[derive(Clone, Default)]
pub(crate) struct Springs {
    pub(super) cache: Rc<RefCell<Cache>>,
    pub(crate) memo: Option<Rc<super::memo::Memo>>,
    /// The opacities of each pose's parts at each step from 0, by pose.
    pub(super) poses: Rc<RefCell<HashMap<NodeId, Vec<Vec<f64>>>>>,
    /// The host's values for parameters, by morph ID.
    pub(crate) inputs: Rc<super::parameter::Inputs>,
    /// Checked tracks' schedules, by track and value type.
    pub(super) tracks: Rc<RefCell<HashMap<TrackKey, super::Schedule>>>,
    /// Read the pose before springs, as an IK chain does.
    pub(super) before: bool,
    /// The step whose inputs this sample reads, if it is one.
    pub(super) step: Option<i64>,
}

impl std::fmt::Debug for Springs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Springs")
            .field("before", &self.before)
            .field("step", &self.step)
            .finish_non_exhaustive()
    }
}

#[derive(Default)]
pub(super) struct Cache {
    springs: HashMap<NodeId, Rc<Params>>,
    /// The states of one bone, or one output morph, from one start, indexed by step − start.
    pub(super) runs: HashMap<(NodeId, usize, i64), Vec<State>>,
}

/// One bone's constants.
#[derive(Clone, Copy, Debug)]
pub(super) struct Constants {
    /// ω₀ = 2π · frequency.
    omega0: f64,
    /// ζ, the damping ratio.
    zeta: f64,
    pub(super) reach: f64,
    /// What multiplies φ: the bone's swing, or the output morph's weight per degree.
    pub(super) scale: f64,
}

/// A checked spring: each bone's constants, and its starts in increasing order, step 0 first.
pub(super) struct Params {
    pub(super) constants: Vec<Constants>,
    pub(super) starts: Vec<i64>,
    pub(super) inputs: Vec<super::physics::Binding>,
}

/// The inputs at one step: P, θ in radians, and ρ.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Input {
    pub(super) pivot: Vec2,
    pub(super) theta: f64,
    pub(super) rho: f64,
}

/// φ and ω after one step, with that step's inputs.
#[derive(Clone, Copy, Debug)]
pub(super) struct State {
    pub(super) phi: f64,
    omega: f64,
    pub(super) input: Input,
}

/// Quantities that are constant while advancing one bone. An ancestor's
/// *full* transform includes its own swing, but the current bone's input is
/// its kinematic pose before its own swing.
struct InputPath<'a, 'i> {
    bone: Node<'a, 'i>,
    determinant: Option<f64>,
    parents: Vec<(Node<'a, 'i>, Option<Affine>)>,
    local: Option<(Affine, Point)>,
}

impl State {
    /// The state at a run's start: at rest, with that step's inputs.
    pub(super) fn rest(input: Input) -> State {
        State {
            phi: 0.0,
            omega: 0.0,
            input,
        }
    }
}

/// Map an angle in radians into (−π, π]: wrap(x) = x − 2π · ⌈(x − π) / 2π⌉.
fn wrap(x: f64) -> f64 {
    x - 2.0 * PI * ((x - PI) / (2.0 * PI)).ceil()
}

/// One step of the update, after `previous` and with `earlier` the inputs one step before that.
pub(super) fn advance(c: Constants, previous: State, earlier: Input, input: Input) -> State {
    let h2 = H * H;
    let (p, p1, p2) = (input.pivot, previous.input.pivot, earlier.pivot);
    let a = Vec2::new(
        (p.x - 2.0 * p1.x + p2.x) / h2,
        (p.y - 2.0 * p1.y + p2.y) / h2,
    );
    let (t, t1, t2) = (input.theta, previous.input.theta, earlier.theta);
    let turn = (wrap(t - t1) - wrap(t1 - t2)) / h2;
    let x = Vec2::new(t.cos(), t.sin());
    let alpha =
        -c.omega0 * c.omega0 * previous.phi - 2.0 * c.zeta * c.omega0 * previous.omega - turn
            + input.rho * x.dot(a) / c.reach;
    let omega = previous.omega + H * alpha;
    let phi = previous.phi + H * omega;
    State { phi, omega, input }
}

/// k = ⌊t / h⌋ and f = t / h − k, from the rational instant.
pub(super) fn instant(t: &Time) -> Option<(i64, f64)> {
    let steps = t * Time::from_integer(BigInt::from(STEPS));
    let k = steps.floor();
    let f = (&steps - &k).to_f64()?;
    let k = k.to_integer().to_i64()?;
    // Fractional instants also read the following step.
    if f > 0.0 {
        k.checked_add(1)?;
    }
    Some((k, f))
}

/// The step a reset at `r` starts: ⌈r / h⌉, or none at or before 0.
fn reset_step(r: &Time) -> Option<i64> {
    if !r.is_positive() {
        return None;
    }
    (r * Time::from_integer(BigInt::from(STEPS)))
        .ceil()
        .to_integer()
        .to_i64()
}

/// The latest start at or before step `k`.
pub(super) fn start(starts: &[i64], k: i64) -> i64 {
    starts.iter().rev().copied().find(|s| *s <= k).unwrap_or(0)
}

/// The IDs a spring's `bones` names, in order.
fn bones<'a>(spring: Node<'a, '_>) -> Vec<&'a str> {
    spring
        .unqualified_attribute("bones")
        .unwrap_or("")
        .split_ascii_whitespace()
        .collect()
}

/// The links of a spring: its bones, or the morphs it writes.
fn links(spring: Node) -> usize {
    if spring.has_unqualified_attribute("morphs") {
        super::physics::outputs(spring).len()
    } else {
        bones(spring).len()
    }
}

/// The group that declares `id`, if a group does.
fn group<'a, 'i>(node: Node<'a, 'i>, id: &str) -> Option<Node<'a, 'i>> {
    declaration(node, id).filter(|n| is(*n, "group"))
}

fn in_plane(node: Node) -> bool {
    node.ancestors().skip(1).any(|n| is(n, "plane"))
}

pub(super) fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

/// The frame rate of the document's scene, at which a frame count in `resets` resolves.
pub(super) fn scene_rate(node: Node) -> Option<Time> {
    node.document()
        .root_element()
        .unqualified_attribute("frame-rate")
        .and_then(|r| super::rate(r).ok())
}

/// A reset instant, written as `begin` is.
pub(super) fn reset(token: &str, rate: Option<Time>) -> std::result::Result<Time, String> {
    let clock = Sample::base(rate);
    clock.placement_time(token).map_err(|_| {
        format!(
            "invalid reset \"{token}\"; a reset is an integer frame count with f or exact seconds with s"
        )
    })
}

/// Document checks of one `spring`, in the order of the chapter's report table.
pub(super) fn check<'a, 'i>(spring: Node<'a, 'i>) -> std::result::Result<(), Refusal<'a, 'i>> {
    let fail = |message: String| Err((spring, message));
    if in_plane(spring) {
        return fail("a spring cannot be inside a <plane>".into());
    }
    if spring.has_unqualified_attribute("morphs") {
        if spring.has_unqualified_attribute("bones") {
            return fail("a spring turns bones or writes morphs, not both".into());
        }
        return super::physics::check(spring);
    }
    let parent = spring.parent_element().expect("the scene is the root");
    let names = bones(spring);
    let first = names.first().and_then(|id| group(spring, id));
    if !matches!(tag(parent), "scene" | "group" | "sequence")
        || first.is_some_and(|a| a.parent_element() != Some(parent))
    {
        return fail("a spring is a direct child of its first bone's parent".into());
    }
    if let Some(child) = spring.children().find(Node::is_element) {
        return Err((child, "a spring has no children".into()));
    }
    if character_data(spring) {
        return fail("unexpected character data".into());
    }
    if !spring.has_unqualified_attribute("bones") {
        return fail("missing required attribute bones".into());
    }
    if names.is_empty() {
        return fail("bones must name one or more groups".into());
    }
    for (i, name) in names.iter().enumerate() {
        if names[..i].contains(name) {
            return fail(format!("bone \"{name}\" is listed twice"));
        }
    }
    // Names are looked up before the chain is checked.
    for name in &names {
        match declaration(spring, name) {
            None => return fail(format!("no group has id \"{name}\"")),
            Some(other) if !is(other, "group") => {
                return fail(format!(
                    "\"{name}\" names a <{}>, not a <group>",
                    tag(other)
                ));
            }
            Some(_) => {}
        }
    }
    for pair in names.windows(2) {
        let (outer, inner) = (group(spring, pair[0]), group(spring, pair[1]));
        if inner.and_then(|g| g.parent_element()) != outer {
            return fail(format!(
                "\"{}\" is not a direct child group of \"{}\"",
                pair[1], pair[0]
            ));
        }
    }
    for name in &names {
        named_group(spring, name, "a spring").map_err(|message| (spring, message))?;
    }
    values(spring, names.len()).map_err(|message| (spring, message))?;
    let doc = spring.document();
    for name in &names {
        if let Some(earlier) = doc
            .descendants()
            .take_while(|n| *n != spring)
            .find(|n| is(*n, "spring") && bones(*n).contains(name))
        {
            return fail(format!(
                "bone \"{name}\" is already in the spring at {}",
                position(earlier)
            ));
        }
    }
    for name in &names {
        if let Some(ik) = doc.descendants().find(|n| {
            is(*n, "ik")
                && n.unqualified_attribute("bones")
                    .is_some_and(|b| b.split_ascii_whitespace().any(|t| t == *name))
        }) {
            return fail(format!(
                "bone \"{name}\" is in the IK chain at {}; a spring cannot turn an IK bone",
                position(ik)
            ));
        }
    }
    Ok(())
}

/// Checks of a spring's constants and resets, for `n` links: bones or output morphs.
pub(super) fn values(spring: Node, n: usize) -> std::result::Result<(), String> {
    const PARAMETERS: [&str; 4] = ["frequency", "damping", "reach", "scale"];
    for name in &PARAMETERS[..3] {
        if !spring.has_unqualified_attribute(name) {
            return Err(format!("missing required attribute {name}"));
        }
    }
    let mut lists = Vec::with_capacity(4);
    for name in PARAMETERS {
        let mut list = Vec::new();
        for token in spring
            .unqualified_attribute(name)
            .unwrap_or("1")
            .split_ascii_whitespace()
        {
            let Some(value) = number(token) else {
                return Err(format!(
                    "invalid {name} \"{token}\"; a spring value is a finite number"
                ));
            };
            list.push((value, token));
        }
        lists.push(list);
    }
    // A scale may be negative, to mirror the swing, or 0.
    for (name, list) in PARAMETERS.iter().zip(&lists).take(3) {
        if list.iter().any(|(v, _)| *v <= 0.0) {
            return Err(format!("{name} must be greater than 0"));
        }
    }
    for (name, list) in PARAMETERS.iter().zip(&lists) {
        if list.len() != 1 && list.len() != n {
            let choices = if n == 1 {
                "1".to_owned()
            } else {
                format!("1 or {n}")
            };
            return Err(format!(
                "{name} has {}; give {choices}",
                plural(list.len(), "value")
            ));
        }
    }
    for (value, token) in &lists[0] {
        if 2.0 * PI * value / STEPS as f64 >= 1.0 {
            return Err(format!(
                "frequency {token} is too high; 2π × frequency / 240 must be below 1"
            ));
        }
    }
    // The rate uses the previous rate for damping. At the negative unit
    // root the step's characteristic polynomial is 4 - q² - 4ζq.
    for i in 0..n {
        let (frequency, _) = lists[0][i % lists[0].len()];
        let (damping, _) = lists[1][i % lists[1].len()];
        let q = 2.0 * PI * frequency / STEPS as f64;
        if q * q + 4.0 * (damping * q) >= 4.0 {
            return Err(format!("unstable frequency and damping at link {}", i + 1));
        }
    }
    if let Some(raw) = spring.unqualified_attribute("resets") {
        let rate = scene_rate(spring);
        let mut instants = Vec::new();
        for token in raw.split_ascii_whitespace() {
            instants.push(reset(token, rate.clone())?);
        }
        if instants.is_empty() {
            return Err("resets names no instant".into());
        }
        if !instants.windows(2).all(|w| w[0] < w[1]) {
            return Err("resets must strictly increase".into());
        }
    }
    Ok(())
}

/// The constants and starts of a checked spring.
fn params(spring: Node, rate: Option<Time>) -> Result<Params> {
    let bones = links(spring);
    let list = |name| -> Result<Vec<f64>> {
        spring
            .unqualified_attribute(name)
            .unwrap_or("")
            .split_ascii_whitespace()
            .map(|t| number(t).ok_or_else(|| at(spring, format!("invalid {name}"))))
            .collect()
    };
    let (frequency, damping, reach) = (list("frequency")?, list("damping")?, list("reach")?);
    let scale = if spring.has_unqualified_attribute("scale") {
        list("scale")?
    } else {
        vec![1.0]
    };
    let one = |values: &[f64], i: usize| values[if values.len() == 1 { 0 } else { i }];
    let constants = (0..bones)
        .map(|i| Constants {
            omega0: 2.0 * PI * one(&frequency, i),
            zeta: one(&damping, i),
            reach: one(&reach, i),
            scale: one(&scale, i),
        })
        .collect();
    let mut starts = vec![0];
    for token in spring
        .unqualified_attribute("resets")
        .unwrap_or("")
        .split_ascii_whitespace()
    {
        let r = reset(token, rate.clone()).map_err(|e| at(spring, e))?;
        if let Some(step) = reset_step(&r)
            && starts.last() != Some(&step)
        {
            starts.push(step);
        }
    }
    Ok(Params {
        constants,
        starts,
        inputs: super::physics::bindings(spring)?,
    })
}

impl Sample {
    /// This sample with every spring left out: the pose of stages 1 and 2 that IK reads.
    pub(super) fn before_springs(&self) -> Sample {
        let mut sample = self.clone();
        sample.springs.before = true;
        sample
    }

    /// The sample at step `k` that reads a spring's inputs, sharing this document's states.
    pub(super) fn at_step(&self, k: i64) -> Sample {
        Sample {
            time: Some(Time::new(BigInt::from(k), BigInt::from(STEPS))),
            rate: self.rate.clone(),
            skins: self.skins.clone(),
            springs: Springs {
                before: false,
                step: Some(k),
                ..self.springs.clone()
            },
        }
    }

    /// The swing a spring adds to `group`'s kinematic `rotate`, in degrees, if the group is a
    /// spring bone and this sample has an instant.
    pub(super) fn spring_turn(&self, group: Node) -> Result<Option<f64>> {
        if self.springs.before {
            return Ok(None);
        }
        let Some(t) = &self.time else {
            return Ok(None); // Base is not an instant, and no spring swings there.
        };
        let Some((spring, index)) = self.chain(group, "spring") else {
            return Ok(None);
        };
        let swing = self.swing(spring, index, group, t);
        if self.springs.step.is_some() {
            return swing.map(Some);
        }
        swing.map(Some).map_err(|e| e.replace(READER, INSTANT))
    }

    /// σ · φ(t) in degrees.
    fn swing(&self, spring: Node, index: usize, bone: Node, t: &Time) -> Result<f64> {
        if t.is_negative() {
            return Ok(0.0);
        }
        let (k, f) = instant(t).ok_or_else(|| at(spring, "the instant is out of range"))?;
        let mut phi = self.phi(spring, index, bone, k)?;
        if f > 0.0 {
            let next = self.phi(spring, index, bone, k + 1)?;
            phi = (1.0 - f) * phi + f * next;
        }
        let sigma = if self.determinant(on_timeline(bone).skip(1))? < 0.0 {
            -1.0
        } else {
            1.0
        };
        let scale = self.params(spring)?.constants[index].scale;
        Ok(sigma * scale * phi.to_degrees())
    }

    /// The determinant of the composed linear maps of `nodes`: the product of their scales,
    /// since a rotation and a skew keep areas.
    fn determinant<'a, 'i: 'a>(&self, nodes: impl Iterator<Item = Node<'a, 'i>>) -> Result<f64> {
        let mut det = 1.0;
        for node in nodes.filter(|n| matches!(tag(*n), "shape" | "group" | "sequence")) {
            det *= self.scalar(node, "scale-x", Some(1.0))?
                * self.scalar(node, "scale-y", Some(1.0))?;
        }
        Ok(det)
    }

    pub(super) fn params(&self, spring: Node) -> Result<Rc<Params>> {
        if let Some(params) = self.springs.cache.borrow().springs.get(&spring.id()) {
            return Ok(params.clone());
        }
        let params = Rc::new(params(spring, self.rate.clone())?);
        self.springs
            .cache
            .borrow_mut()
            .springs
            .insert(spring.id(), params.clone());
        Ok(params)
    }

    /// φ_k of bone `index` of `spring`, run from the latest start at or before `k`.
    fn phi(&self, spring: Node, index: usize, bone: Node, k: i64) -> Result<f64> {
        let params = self.params(spring)?;
        let s = start(&params.starts, k);
        let constants = params.constants[index];
        let key = (bone.id(), index, s);
        let mut path = None;
        loop {
            // Inputs read other bones' states, so no borrow is held while they are read.
            let (len, previous, earlier) = {
                let cache = self.springs.cache.borrow();
                match cache.runs.get(&key) {
                    Some(run) if run.len() as i64 > k - s => {
                        return Ok(run[(k - s) as usize].phi);
                    }
                    // An input before the start reads its value at the start.
                    Some(run) => (
                        run.len(),
                        run.last().copied(),
                        run[run.len().saturating_sub(2)].input,
                    ),
                    None => (0, None, Input::default()),
                }
            };
            let path = path.get_or_insert_with(|| self.input_path(bone));
            let input = self.input(spring, path, s + len as i64)?;
            let state = match previous {
                None => State {
                    phi: 0.0,
                    omega: 0.0,
                    input,
                },
                Some(previous) => advance(constants, previous, earlier, input),
            };
            self.springs
                .cache
                .borrow_mut()
                .runs
                .entry(key)
                .or_default()
                .push(state);
        }
    }

    fn bone_pose(&self, bone: Node) -> Result<(Affine, Point)> {
        let local = self.local_map(bone, self.kinematic_rotate(bone)?)?;
        let scalar = |name| self.scalar(bone, name, Some(0.0));
        let pivot = Point::new(
            scalar("translate-x")? + scalar("pivot-x")?,
            scalar("translate-y")? + scalar("pivot-y")?,
        );
        Ok((local, pivot))
    }

    fn input_path<'a, 'i>(&self, bone: Node<'a, 'i>) -> InputPath<'a, 'i> {
        let fixed = |node, name| {
            self.tracks(node, name, false).next().is_none()
                && self.tracks(node, name, true).next().is_none()
        };
        let fixed_pose = |node| {
            [
                "translate-x",
                "translate-y",
                "pivot-x",
                "pivot-y",
                "scale-x",
                "scale-y",
                "rotate",
                "skew-x",
            ]
            .iter()
            .all(|name| fixed(node, name))
                && self.chain(node, "ik").is_none()
        };
        // Invalid static values must still be diagnosed on the original
        // read path, in order and at the first requested simulation step.
        let fixed_scale = on_timeline(bone).all(|n| fixed(n, "scale-x") && fixed(n, "scale-y"));
        let determinant = fixed_scale
            .then(|| self.determinant(on_timeline(bone)).ok())
            .flatten();
        let parents = on_timeline(bone)
            .skip(1)
            .filter(|n| matches!(tag(*n), "shape" | "group" | "sequence"))
            .map(|node| {
                let map = if fixed_pose(node) && self.chain(node, "spring").is_none() {
                    self.scalar(node, "rotate", Some(0.0))
                        .and_then(|angle| self.local_map(node, angle))
                        .ok()
                } else {
                    None
                };
                (node, map)
            })
            .collect();
        let local = fixed_pose(bone)
            .then(|| self.bone_pose(bone).ok())
            .flatten();
        InputPath {
            bone,
            determinant,
            parents,
            local,
        }
    }

    /// The inputs of `bone` at step `k`: its kinematic pose there after stages 1 and 2, with
    /// every spring bone among its ancestors turned by its own φ_k.
    fn input(&self, spring: Node, path: &InputPath, k: i64) -> Result<Input> {
        let bone = path.bone;
        let step = self.at_step(k);
        let named = |e: String| e.replace(INSTANT, &format!("step {k}"));
        let det = match path.determinant {
            Some(det) => det,
            None => step.determinant(on_timeline(bone)).map_err(named)?,
        };
        if det == 0.0 || !det.is_finite() {
            return Err(refusal(
                spring,
                &format!(
                    "bone \"{}\" has a singular world map at step {k}, read by the sample at {READER}",
                    bone.unqualified_attribute("id").unwrap_or("")
                ),
            ));
        }
        let mut parent = Affine::IDENTITY;
        for &(node, map) in &path.parents {
            let m = match map {
                Some(m) => m,
                None => step.parent_map(node).map_err(named)?,
            };
            parent = m * parent;
        }
        let (local, pivot) = match path.local {
            Some(local) => local,
            None => step.bone_pose(bone).map_err(named)?,
        };
        let pivot = parent * pivot;
        let [a, b, ..] = (parent * local).as_coeffs();
        Ok(Input {
            pivot: pivot.to_vec2(),
            theta: b.atan2(a),
            rho: if det < 0.0 { -1.0 } else { 1.0 },
        })
    }
}

impl Default for Input {
    fn default() -> Self {
        Self {
            pivot: Vec2::ZERO,
            theta: 0.0,
            rho: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::{frame_time, rate, seconds};
    use roxmltree::Document;

    fn sample(t: Time, fps: &str) -> Sample {
        Sample {
            time: Some(t),
            rate: Some(rate(fps).unwrap()),
            ..Sample::base(None)
        }
    }

    fn at_frame(frame: &str) -> Sample {
        sample(frame_time(frame, &rate("24").unwrap()).unwrap(), "24")
    }

    fn rotate(sample: &Sample, doc: &Document, id: &str) -> f64 {
        let group = doc
            .descendants()
            .find(|n| is(*n, "group") && n.unqualified_attribute("id") == Some(id))
            .unwrap();
        sample.scalar(group, "rotate", Some(0.0)).unwrap()
    }

    fn close(got: f64, want: f64, tolerance: f64) {
        assert!((got - want).abs() <= tolerance, "got {got}, want {want}");
    }

    /// The pendulum of case 01: `base` steps 24 right at frame 1, at `fps`, with `extra` on the
    /// spring and `keys` on base.
    fn pendulum(fps: &str, extra: &str) -> String {
        format!(
            r#"<scene frame-rate="{fps}"><group id="base">
              <animate attributeName="translate-x" fill="freeze">
                <key time="0s" value="0" ease="hold"/><key time="1/24s" value="24" ease="hold"/>
                <key time="2s" value="24"/></animate>
              <spring bones="bob" frequency="2" damping="0.2" reach="48" {extra}/>
              <group id="bob" pivot-x="100" pivot-y="20"/></group></scene>"#
        )
    }

    const PENDULUM: Constants = Constants {
        omega0: 4.0 * PI,
        zeta: 0.2,
        reach: 48.0,
        scale: 1.0,
    };

    #[test]
    fn a_held_step_is_one_impulse_and_then_rings_down() {
        let at = |x| Input {
            pivot: Vec2::new(x, 20.0),
            theta: 0.0,
            rho: 1.0,
        };
        let still = State {
            phi: 0.0,
            omega: 0.0,
            input: at(100.0),
        };
        // Step 10: a_x = 24 / h², α = 0.5 / h², ω = 0.5 / h = 120 and φ = 0.5 rad.
        let ten = advance(PENDULUM, still, at(100.0), at(124.0));
        close(ten.omega, 120.0, 1e-9);
        close(ten.phi, 0.5, 1e-12);
        // Step 11: a_x = −24 / h², so ω = −0.5 (h ω₀² + 2ζω₀) and φ = 0.5 + h ω.
        let eleven = advance(PENDULUM, ten, at(100.0), at(124.0));
        let omega = -0.5 * (H * PENDULUM.omega0.powi(2) + 2.0 * 0.2 * PENDULUM.omega0);
        close(eleven.omega, omega, 1e-9);
        close(eleven.phi, 0.5 + H * omega, 1e-12);
        close(eleven.phi, 0.488157, 1e-6);
        // The same through a document: frame 1 is step 10, and frame 0 has not moved.
        let source = pendulum("24", "");
        let doc = Document::parse(&source).unwrap();
        close(rotate(&at_frame("0"), &doc, "bob"), 0.0, 0.0);
        close(rotate(&at_frame("1"), &doc, "bob"), 28.6478898, 1e-6);
        close(rotate(&at_frame("2"), &doc, "bob"), 19.4687037, 1e-6);
    }

    #[test]
    fn scale_multiplies_the_swing_and_not_the_motion() {
        let source = pendulum("24", r#"scale="-0.5""#);
        let doc = Document::parse(&source).unwrap();
        close(rotate(&at_frame("1"), &doc, "bob"), -14.3239449, 1e-6);
        close(rotate(&at_frame("2"), &doc, "bob"), -9.73435185, 1e-6);
    }

    #[test]
    fn the_last_step_can_be_sampled_but_has_no_next_step() {
        let last = seconds("9223372036854775807/240s").unwrap();
        assert_eq!(instant(&last), Some((i64::MAX, 0.0)));
        assert_eq!(instant(&(last + seconds("1/480s").unwrap())), None);
    }

    #[test]
    fn instants_between_steps_blend_the_two_steps_around_them() {
        assert_eq!(instant(&seconds("1/25s").unwrap()), Some((9, 0.6)));
        assert_eq!(instant(&seconds("1/24s").unwrap()), Some((10, 0.0)));
        assert_eq!(instant(&seconds("0.5s").unwrap()), Some((120, 0.0)));
        // At 25 fps frame 1 is 9.6 steps: 0.4 φ₉ + 0.6 φ₁₀, leaning before the pivot moves.
        let source = pendulum("25", "");
        let doc = Document::parse(&source).unwrap();
        let at = |frame| sample(frame_time(frame, &rate("25").unwrap()).unwrap(), "25");
        close(rotate(&at("1"), &doc, "bob"), 0.6 * 28.6478898, 1e-6);
        close(rotate(&at("2"), &doc, "bob"), 20.3600660, 1e-6);
        // Before 0 nothing swings.
        close(rotate(&at("-1"), &doc, "bob"), 0.0, 0.0);
    }

    #[test]
    fn a_reset_between_steps_takes_the_next_step() {
        let starts = |resets: &str| {
            let source = pendulum("24", &format!(r#"resets="{resets}""#));
            let doc = Document::parse(&source).unwrap();
            let spring = doc.descendants().find(|n| is(*n, "spring")).unwrap();
            params(spring, scene_rate(spring)).unwrap().starts
        };
        assert_eq!(starts("12f"), [0, 120]);
        assert_eq!(starts("0.049s"), [0, 12]); // 11.76 steps.
        assert_eq!(starts("0.05s"), [0, 12]);
        assert_eq!(starts("-1s 0s"), [0]);
        assert_eq!(starts("1/480s 1/240s"), [0, 1]);
        assert_eq!(start(&[0, 12], 11), 0);
        assert_eq!(start(&[0, 12], 12), 12);
        // After the reset at step 12 the base is still: frame 1 keeps its swing, frame 2 is 0.
        let source = pendulum("24", r#"resets="0.049s""#);
        let doc = Document::parse(&source).unwrap();
        close(rotate(&at_frame("1"), &doc, "bob"), 28.6478898, 1e-6);
        close(rotate(&at_frame("2"), &doc, "bob"), 0.0, 0.0);
        // A reset at 9.6 steps starts step 10, where the pivot has already jumped: the jump
        // lands at the start and swings nothing. Step 9 would have taken it as an impulse.
        let source = pendulum("24", r#"resets="0.04s""#);
        let doc = Document::parse(&source).unwrap();
        close(rotate(&at_frame("1"), &doc, "bob"), 0.0, 0.0);
    }

    #[test]
    fn turns_wrap_the_shorter_way_and_the_seam_reads_plus_pi() {
        assert_eq!(wrap(PI), PI);
        assert_eq!(wrap(-PI), PI);
        assert_eq!(wrap(0.0), 0.0);
        close(wrap(PI + 0.25), -PI + 0.25, 1e-12);
        close(wrap(-PI - 0.25), PI - 0.25, 1e-12);
        close(wrap(2.0 * PI), 0.0, 1e-12);
        // A turn from 179° to −179° is 2°, not −358°: θ″ is small and the bob hardly swings.
        let one = Input {
            pivot: Vec2::ZERO,
            theta: 179f64.to_radians(),
            rho: 1.0,
        };
        let other = Input {
            theta: -179f64.to_radians(),
            ..one
        };
        let still = State {
            phi: 0.0,
            omega: 0.0,
            input: one,
        };
        close(
            advance(PENDULUM, still, one, other).phi,
            -2f64.to_radians(),
            1e-12,
        );
    }

    #[test]
    fn a_child_updates_after_its_parent_and_keeps_its_world_angle() {
        let doc = Document::parse(
            r#"<scene frame-rate="24"><group id="base">
              <animate attributeName="translate-x" fill="freeze">
                <key frame="0" value="0" ease="linear"/><key frame="6" value="24" ease="hold"/>
                <key frame="48" value="24"/></animate>
              <spring bones="l1 l2" frequency="2" damping="0.3" reach="30"/>
              <group id="l1" pivot-x="100" pivot-y="10">
                <group id="l2" pivot-x="100" pivot-y="40"/></group></group></scene>"#,
        )
        .unwrap();
        // Step 1: l1 swings by 0.4 / 30 rad; l2, turned with it, turns back by about as much.
        let one = sample(Time::new(1.into(), 240.into()), "24");
        let parent = rotate(&one, &doc, "l1");
        let child = rotate(&one, &doc, "l2");
        close(parent, (0.4f64 / 30.0).to_degrees(), 1e-9);
        close(child, -parent, 1e-3);
        assert!(child + parent < 0.0, "{child} + {parent}");
        // Case 09's frames.
        close(rotate(&at_frame("1"), &doc, "l1"), 6.3442755, 1e-6);
        close(
            rotate(&at_frame("1"), &doc, "l1") + rotate(&at_frame("1"), &doc, "l2"),
            2.3406214,
            1e-6,
        );
    }

    #[test]
    fn a_mirrored_parent_writes_sigma_phi_and_a_mirrored_bone_pushes_with_rho() {
        let doc = Document::parse(
            r#"<scene frame-rate="24">
              <group id="base-a"><animate attributeName="translate-x" fill="freeze">
                  <key frame="0" value="0" ease="hold"/><key frame="1" value="24" ease="hold"/>
                  <key frame="48" value="24"/></animate>
                <group id="mirror-a" pivot-x="30" scale-x="-1">
                  <spring bones="a" frequency="2" damping="0.2" reach="48"/>
                  <group id="a" pivot-x="30" pivot-y="20"/></group></group>
              <group id="base-c"><animate attributeName="translate-x" fill="freeze">
                  <key frame="0" value="0" ease="hold"/><key frame="1" value="24" ease="hold"/>
                  <key frame="48" value="24"/></animate>
                <spring bones="c" frequency="2" damping="0.2" reach="48"/>
                <group id="c" pivot-x="150" pivot-y="20" scale-x="-1"/></group></scene>"#,
        )
        .unwrap();
        // Both push with ρ = −1 against an axis that points left, so φ = +0.5 rad. Under the
        // mirrored parent σ = −1 writes −φ, which the mirror turns clockwise on screen.
        close(rotate(&at_frame("1"), &doc, "a"), -28.6478898, 1e-6);
        close(rotate(&at_frame("1"), &doc, "c"), 28.6478898, 1e-6);
    }

    #[test]
    fn a_replay_path_keeps_moving_scales_and_parent_swings_live() {
        let doc = Document::parse(
            r#"<scene frame-rate="24"><group translate-x="8">
              <morph id="lean" min="-1" max="1"/>
              <group>
                <morph-target morph="lean" scale-x="-1"/>
                <spring bones="a b" frequency="2" damping="0.2" reach="30"/>
                <group id="a" pivot-x="4">
                  <group id="b" pivot-y="30"/>
                </group>
              </group>
            </group></scene>"#,
        )
        .unwrap();
        let b = doc
            .descendants()
            .find(|n| n.attribute("id") == Some("b"))
            .unwrap();
        let sample = Sample::new(&doc, None, &["lean=0@0f,1@1f".into()]).unwrap();
        let path = sample.input_path(b);
        assert!(path.local.is_some()); // Only the bone's own swing changes.
        assert!(path.determinant.is_none());
        assert!(path.parents[0].1.is_none()); // Parent bone swings.
        assert!(path.parents[1].1.is_none()); // Carrier has a scale target.
        assert!(path.parents[2].1.is_some()); // Fixed translation.
        // Frame 1 itself has an invertible map. The singularity halfway
        // through the replay must still be reported at the offending step.
        let late = sample.at(Some(seconds("1/24s").unwrap()));
        let error = late.scalar(b, "rotate", Some(0.0)).unwrap_err();
        assert!(error.contains("singular world map at step 5"), "{error}");
        let early = sample.at(Some(seconds("1/240s").unwrap()));
        assert_ne!(early.scalar(b, "rotate", Some(0.0)).unwrap(), 0.0);
    }

    #[test]
    fn a_cached_seek_equals_a_cold_replay() {
        let source = pendulum("24", "");
        let doc = Document::parse(&source).unwrap();
        let shared = at_frame("48");
        let late = rotate(&shared, &doc, "bob");
        let mut early = shared.clone();
        early.time = at_frame("2").time;
        assert_eq!(
            rotate(&early, &doc, "bob"),
            rotate(&at_frame("2"), &doc, "bob")
        );
        assert_eq!(late, rotate(&at_frame("48"), &doc, "bob"));
    }
}
