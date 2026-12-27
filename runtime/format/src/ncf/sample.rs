use super::UnqualifiedAttributes;
use super::path_data::PathData;
use super::time::{integer, key_time};
use super::{ExactTime, FrameRate, finite};
use crate::model::{Colour, Easing};
use anyhow::{Context, Result, bail, ensure};
use num_traits::{Signed, ToPrimitive};
use roxmltree::Node;
use std::borrow::Cow;

mod gain;
mod tracks;
pub use gain::SequenceGain;
pub use tracks::Tracks;
use tracks::{Counted, Kind, Now};

/// Sample an owner's properties without changing the authored tree. Pass
/// the timeline of the owner, which is the parent clock for a placement.
#[derive(Clone, Copy, Debug)]
pub struct Sample<'a> {
    pub time: Option<&'a ExactTime>,
    pub rate: Option<&'a FrameRate>,
    /// What was read from the document before, with the same rate. Without it
    /// every value reads its keys again.
    pub tracks: Option<&'a Tracks>,
}

/// The sampled 2D view in scene coordinates, with roll in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraView {
    pub center: [f64; 2],
    pub zoom: f64,
    pub roll: f64,
}

#[derive(Clone, Debug, PartialEq)]
struct Key<T, Time = ExactTime> {
    value: T,
    time: Time,
    easing: Easing,
}

#[derive(Clone, Debug, PartialEq)]
struct Track<T, Time = ExactTime> {
    keys: Vec<Key<T, Time>>,
    end: Time,
    freeze: bool,
}

impl<'a> Track<Node<'a, 'a>> {
    fn from_node(
        node: Node<'a, 'a>,
        rate: &FrameRate,
    ) -> Result<(Self, Option<ncf_motion::Action>)> {
        let track = Self::local_keys(node, rate)?;
        let action = ncf_motion::Action::for_track(node, rate).map_err(anyhow::Error::msg)?;
        Ok((track, action))
    }

    fn local_keys(node: Node<'a, 'a>, rate: &FrameRate) -> Result<Self> {
        let repeat = integer(node.unqualified_attribute("repeatCount").unwrap_or("1"))?;
        ensure!(repeat.is_positive(), "repeatCount must be positive");
        let freeze = node.unqualified_attribute("fill") == Some("freeze");
        let mut keys: Vec<Key<Node>> = Vec::new();
        let mut children = node.children().filter(Node::is_element).peekable();
        while let Some(key) = children.next() {
            let parse = || {
                ensure!(key.has_tag_name("key"), "expected a <key>");
                let time = key_time(key, rate)?;
                if let Some(previous) = keys.last() {
                    ensure!(
                        previous.time < time,
                        "a key must follow the preceding key's instant"
                    );
                }
                let easing = parse_easing(key, children.peek().is_none())?;
                ensure!(
                    key.has_unqualified_attribute("value"),
                    "a key needs a value"
                );
                Ok(Key {
                    value: key,
                    time,
                    easing,
                })
            };
            keys.push(located(key, parse)?);
        }
        ensure!(keys.len() >= 2, "an animation needs at least two keys");
        let first = &keys[0].time;
        let final_key = &keys.last().unwrap().time;
        let end = first + (final_key - first) * repeat;
        Ok(Self { keys, end, freeze })
    }

    fn clock<'b>(
        &'b self,
        time: &'b ExactTime,
        action: Option<&ncf_motion::Action>,
    ) -> Option<(Cow<'b, ExactTime>, Cow<'b, ExactTime>)> {
        let first = &self.keys[0].time;
        match action {
            Some(action) => action
                .samples(time, first, &self.end, self.freeze, false)
                .max_by(|a, b| a.1.cmp(&b.1))
                .map(|(local, priority, _)| (Cow::Owned(local), Cow::Owned(priority))),
            None => Some((Cow::Borrowed(time), Cow::Borrowed(first))),
        }
    }
}

// Both the document reader and the PCM mix use this selection rule. Keys can
// stand at whole numbers without rounding the ones that can't.
trait Position<Time>: Sized {
    fn is_before(&self, time: &Time) -> bool;
    fn is_at(&self, time: &Time) -> bool;
    /// The same moment of the first run, which goes from `start` to `last`.
    fn repeated(self, start: &Time, last: &Time) -> Self;
    fn fraction(&self, left: &Time, right: &Time) -> f64;
}

impl Position<ExactTime> for Cow<'_, ExactTime> {
    fn is_before(&self, time: &ExactTime) -> bool {
        **self < *time
    }

    fn is_at(&self, time: &ExactTime) -> bool {
        **self == *time
    }

    fn repeated(self, start: &ExactTime, last: &ExactTime) -> Self {
        Cow::Owned(start + ((&*self - start) % (last - start)))
    }

    fn fraction(&self, left: &ExactTime, right: &ExactTime) -> f64 {
        // A finite nonnegative ratio below one always fits in an f64.
        ((&**self - left) / (right - left)).to_f64().unwrap()
    }
}

impl<T, Time> Track<T, Time> {
    fn select(&self, position: impl Position<Time>) -> Option<(usize, Option<f64>)> {
        let start = &self.keys[0].time;
        if position.is_before(start) {
            return None;
        }
        if !position.is_before(&self.end) {
            return self.freeze.then(|| (self.keys.len() - 1, None));
        }
        let last = &self.keys.last().unwrap().time;
        let position = if position.is_before(last) {
            position
        } else {
            position.repeated(start, last)
        };
        let index = (self.keys).partition_point(|key| !position.is_before(&key.time)) - 1;
        let left = &self.keys[index];
        let progress = if matches!(left.easing, Easing::Hold) || position.is_at(&left.time) {
            None
        } else {
            let right = &self.keys[index + 1];
            let elapsed = position.fraction(&left.time, &right.time);
            // Matching x/y controls give the identity exactly. Inverting
            // and re-evaluating it can skip a whole entering scatter copy
            // when a signed phase crosses zero.
            Some(match left.easing {
                Easing::Cubic([x1, y1, x2, y2]) if x1 == y1 && x2 == y2 => elapsed,
                easing => easing.progress_with_steps(elapsed, 64),
            })
        };
        Some((index, progress))
    }
}

pub(super) fn parse_easing(key: Node, last: bool) -> Result<Easing> {
    let ease = key.unqualified_attribute("ease");
    let controls = key.unqualified_attribute("keySplines");
    if last {
        ensure!(
            ease.is_none() && controls.is_none(),
            "the last key has no outgoing segment"
        );
        return Ok(Easing::Hold);
    }
    ensure!(
        ease == Some("spline") || controls.is_none(),
        "only spline easing accepts keySplines"
    );
    Ok(match ease {
        Some("hold") => Easing::Hold,
        Some("linear") => Easing::Linear,
        Some("spline") => {
            let controls = controls.context("missing keySplines")?;
            let values = controls
                .split_ascii_whitespace()
                .map(finite)
                .collect::<Result<Vec<_>>>()?;
            let [a, b, c, d] = values.as_slice() else {
                bail!("expected four keySplines controls")
            };
            ensure!(
                values.iter().all(|v| (0.0..=1.0).contains(v)),
                "keySplines controls must be in [0, 1]"
            );
            Easing::Cubic([*a, *b, *c, *d])
        }
        _ => bail!("an outgoing key needs hold, linear, or spline easing"),
    })
}

pub(super) fn track_extent(node: Node, rate: &FrameRate) -> Result<ExactTime> {
    let (track, action) = Track::from_node(node, rate)?;
    Ok(match action {
        Some(action) => action.end().clone(),
        None => track.end,
    })
}

pub(super) fn validate_animation(node: Node, rate: &FrameRate) -> Result<()> {
    // The shared rig walk checks action bindings after the local keys. Resolving
    // them here would incorrectly attribute a bad play to its first track.
    let track = Track::local_keys(node, rate)?;
    // Brush segments report a non-held transition at the owning track.
    if let (Some(owner), Some(target)) = (
        node.parent_element(),
        node.unqualified_attribute("attributeName"),
    ) && matches!(
        (owner.tag_name().name(), target),
        ("brush", "type" | "slice" | "orient" | "overlap" | "seed")
            | (
                "stroke",
                "stroke-profile-widths" | "stroke-profile-positions"
            )
    ) {
        ensure!(
            track
                .keys
                .iter()
                .all(|key| matches!(key.easing, Easing::Hold)),
            "discrete {target} requires hold easing"
        );
    }
    if node.unqualified_attribute("attributeName") == Some("d") {
        let mut previous: Option<(&Key<Node>, PathData)> = None;
        for key in &track.keys {
            let data = located(key.value, || {
                parse_path(key.value.unqualified_attribute("value").unwrap())
            })?;
            if let Some((left, left_data)) = previous
                && !matches!(left.easing, Easing::Hold)
            {
                located(left.value, || compatible_paths(&left_data, &data))?;
            }
            previous = Some((key, data));
        }
    }
    Ok(())
}

pub(super) fn validate_path_data(data: &str) -> Result<()> {
    parse_path(data).map(|_| ())
}

fn parse_path(data: &str) -> Result<PathData> {
    PathData::parse(data).map_err(anyhow::Error::msg)
}

fn compatible_paths(left: &PathData, right: &PathData) -> Result<()> {
    ensure!(
        PathData::compatible(left, right),
        "continuous path keys need matching command structure and coordinate modes"
    );
    Ok(())
}

fn located<T>(node: Node, action: impl FnOnce() -> Result<T>) -> Result<T> {
    action().map_err(|error| {
        let pos = node.document().text_pos_at(node.range().start);
        anyhow::anyhow!(
            "{}:{} <{}>: {error:#}",
            pos.row,
            pos.col,
            node.tag_name().name()
        )
    })
}

pub(super) fn parse_points(raw: &str) -> Result<Vec<[f64; 2]>> {
    raw.split_ascii_whitespace()
        .map(|pair| {
            let (x, y) = pair.split_once(',').context("expected an x,y point pair")?;
            Ok([finite(x)?, finite(y)?])
        })
        .collect()
}

type Interpolation<T> = fn(&T, &T, f64) -> Result<T>;

impl Sample<'_> {
    /// The camera that the scene selects now, on the scene's clock.
    pub fn selected_camera<'n, 'd>(&self, scene: Node<'n, 'd>) -> Result<Option<Node<'n, 'd>>> {
        let cameras = || scene.children().filter(|node| node.has_tag_name("camera"));
        if cameras().next().is_none() && !scene.has_unqualified_attribute("camera") {
            return Ok(None);
        }
        let base = scene
            .unqualified_attribute("camera")
            .context("missing scene camera selector")?;
        let selected = self.discrete(scene, "camera", base, |id| {
            cameras()
                .find(|node| node.unqualified_attribute("id") == Some(id))
                .with_context(|| format!("unknown camera {id:?}"))
        })?;
        Ok(Some(selected))
    }

    pub fn perspective_camera(
        &self,
        scene: Node,
        viewport: [f64; 2],
    ) -> Result<Option<super::perspective::Camera>> {
        let Some(c) = self.selected_camera(scene)? else {
            return Ok(None);
        };
        if c.unqualified_attribute("projection") != Some("perspective") {
            return Ok(None);
        }
        let val = |name, base| self.scalar(c, name, Some(base));
        let camera = super::perspective::Camera {
            position: [
                val("position-x", viewport[0] / 2.)?,
                val("position-y", viewport[1] / 2.)?,
                val("position-z", 1000.)?,
            ],
            rotation: [val("rotate-x", 0.)?, val("rotate-y", 0.)?, val("roll", 0.)?],
            focal_length_mm: val("focal-length-mm", 50.)?,
            sensor_width_mm: val("sensor-width-mm", 36.)?,
            f_stop: val("f-stop", 0.)?,
            focus_distance: val("focus-distance", 1000.)?,
            meters_per_unit: self.scalar(scene, "meters-per-unit", Some(0.001))?,
            clip_near: val("clip-near", 0.1)?,
            clip_far: val("clip-far", 100000.)?,
        };
        located(c, || camera.validate().map_err(anyhow::Error::msg))?;
        Ok(Some(camera))
    }

    pub fn plane_pose(&self, plane: Node) -> Result<super::perspective::PlanePose> {
        let val = |name| self.scalar(plane, name, Some(0.));
        Ok(super::perspective::PlanePose {
            translation: [
                val("translate-x")?,
                val("translate-y")?,
                val("translate-z")?,
            ],
            rotation: [val("rotate-x")?, val("rotate-y")?, val("rotate")?],
        })
    }

    pub fn camera(&self, scene: Node, viewport: [f64; 2]) -> Result<Option<CameraView>> {
        let Some(selected) = self.selected_camera(scene)? else {
            return Ok(None);
        };
        if selected.unqualified_attribute("projection") == Some("perspective") {
            return Ok(None);
        }
        Ok(Some(CameraView {
            center: [
                self.scalar(selected, "center-x", Some(viewport[0] / 2.0))?,
                self.scalar(selected, "center-y", Some(viewport[1] / 2.0))?,
            ],
            zoom: self.scalar(selected, "zoom", Some(1.0))?,
            roll: self.scalar(selected, "roll", Some(0.0))?,
        }))
    }

    pub fn scalar(&self, owner: Node, name: &str, default: Option<f64>) -> Result<f64> {
        let is_there = || default.is_some() || owner.has_unqualified_attribute(name);
        if let (Some(tracks), Some(time)) = (self.tracks, self.time)
            && let Some(value) = tracks.number(owner, name, time)
            && is_there()
        {
            return Ok(value);
        }
        let valid = |value| valid_scalar(owner.tag_name().name(), name, value);
        let value = self.number(owner, name, default, Kind::Number, valid)?;
        if let Some(tracks) = self.tracks {
            tracks.keep_numbers(owner, name);
        }
        Ok(value)
    }

    /// The authored key starting the sampled segment of a single track.
    /// A repeated segment resolves to its original key. Base and frozen
    /// values have no outgoing key.
    pub fn outgoing_key(&self, owner: Node, name: &str) -> Result<Option<ExactTime>> {
        let Some(time) = self.time else {
            return Ok(None);
        };
        let mut tracks = owner.children().filter(|node| {
            node.has_tag_name("animate")
                && node.unqualified_attribute("attributeName") == Some(name)
        });
        let Some(node) = tracks.next() else {
            return Ok(None);
        };
        ensure!(tracks.next().is_none(), "multiple tracks own {name}");
        let (track, action) = located(node, || {
            Track::from_node(node, self.rate.context("a timed scene needs a frame-rate")?)
        })?;
        let Some((local, _)) = track.clock(time, action.as_ref()) else {
            return Ok(None);
        };
        Ok(track.select(local).and_then(|(index, _)| {
            (index + 1 < track.keys.len()).then(|| track.keys[index].time.clone())
        }))
    }

    pub fn scalar_checked(
        &self,
        owner: Node,
        name: &str,
        default: Option<f64>,
        valid: impl Fn(f64) -> bool,
    ) -> Result<f64> {
        self.number(owner, name, default, Kind::Other, valid)
    }

    fn number(
        &self,
        owner: Node,
        name: &str,
        default: Option<f64>,
        kind: Kind,
        valid: impl Fn(f64) -> bool,
    ) -> Result<f64> {
        let check = |value: f64| {
            ensure!(
                value.is_finite() && valid(value),
                "invalid {name} value {value}"
            );
            Ok(value)
        };
        let parse = |raw: &str| check(finite(raw)?);
        let base = located(owner, || match owner.unqualified_attribute(name) {
            Some(raw) => parse(raw),
            None => check(default.with_context(|| format!("missing {name}"))?),
        })?;
        self.property(
            (owner, name, kind),
            base,
            parse,
            Some(|a, b, u| Ok(linear(*a, *b, u))),
        )
    }

    pub fn colour(&self, owner: Node, name: &str) -> Result<[f64; 4]> {
        let base = located(owner, || match owner.unqualified_attribute(name) {
            Some(raw) => parse_colour(raw),
            None if owner.has_tag_name("scene") && name == "background" => Ok([0.0; 4]),
            None => bail!("missing {name}"),
        })?;
        self.property(
            (owner, name, Kind::Color),
            base,
            parse_colour,
            Some(|a, b, u| Ok(std::array::from_fn(|index| linear(a[index], b[index], u)))),
        )
    }

    /// Sample geometry before measuring its contour or placing any attached children.
    pub fn points(&self, owner: Node) -> Result<Vec<[f64; 2]>> {
        let base = located(owner, || {
            parse_points(
                owner
                    .unqualified_attribute("points")
                    .context("missing points")?,
            )
        })?;
        self.property(
            (owner, "points", Kind::Points),
            base,
            parse_points,
            Some(|a, b, u| {
                ensure!(
                    a.len() == b.len(),
                    "continuous points keys need matching point counts"
                );
                Ok(a.iter()
                    .zip(b)
                    .map(|(p, q)| [linear(p[0], q[0], u), linear(p[1], q[1], u)])
                    .collect())
            }),
        )
    }

    /// Read a path in a validated scene, preserving the source spelling at a base,
    /// exact, or held value. Parse only the endpoints of the sampled morph.
    pub fn path_data(&self, owner: Node) -> Result<String> {
        let base = owner.unqualified_attribute("d").context("missing d")?;
        self.property(
            (owner, "d", Kind::Path),
            Cow::Borrowed(base),
            |raw| Ok(Cow::Borrowed(raw)),
            Some(|a, b, progress| {
                let left = parse_path(a)?;
                let right = parse_path(b)?;
                compatible_paths(&left, &right)?;
                Ok(Cow::Owned(
                    PathData::interpolate(&left, &right, progress).into_source(),
                ))
            }),
        )
        .map(Cow::into_owned)
    }

    pub fn string(&self, owner: Node, name: &str, default: &str) -> Result<String> {
        let base = owner.unqualified_attribute(name).unwrap_or(default);
        let parse = |raw: &str| Ok(raw.to_owned());
        self.property((owner, name, Kind::Text), base.to_owned(), parse, None)
    }

    /// A held property with no default stays absent when no track contributes.
    /// An explicitly empty value is still present and must pass its own grammar.
    pub fn optional_string(&self, owner: Node, name: &str) -> Result<Option<String>> {
        let base = owner.unqualified_attribute(name).map(str::to_owned);
        let parse = |raw: &str| Ok(Some(raw.to_owned()));
        self.property((owner, name, Kind::Text), base, parse, None)
    }

    pub fn discrete<T: Clone>(
        &self,
        owner: Node,
        name: &str,
        default: &str,
        parse: impl Fn(&str) -> Result<T>,
    ) -> Result<T> {
        let base = located(owner, || {
            parse(owner.unqualified_attribute(name).unwrap_or(default))
        })?;
        self.property((owner, name, Kind::Other), base, parse, None)
    }

    fn property<'n, T: Clone>(
        &self,
        (owner, name, kind): (Node<'n, 'n>, &str, Kind),
        base: T,
        parse: impl Fn(&'n str) -> Result<T>,
        interpolate: Option<Interpolation<T>>,
    ) -> Result<T> {
        let read = |key: Node<'n, 'n>, easing: &Easing| {
            located(key, || {
                ensure!(
                    interpolate.is_some() || matches!(easing, Easing::Hold),
                    "discrete {name} requires hold easing"
                );
                parse(key.unqualified_attribute("value").unwrap())
            })
        };
        let now = self.time.map(Now::at);
        if let Some(tracks) = self.tracks
            && now != Some(None)
            && let Some(tracks) = tracks.counted(owner, name)
        {
            return counted(
                tracks,
                now.flatten(),
                (owner, kind),
                base,
                read,
                interpolate,
            );
        }
        let mut layers = ncf_motion::Layers::new(base);
        for node in owner.children().filter(|node| {
            node.has_tag_name("animate")
                && node.unqualified_attribute("attributeName") == Some(name)
        }) {
            let (track, action) = located(node, || {
                Track::from_node(node, self.rate.context("a timed scene needs a frame-rate")?)
            })?;
            let keys = track.keys.iter();
            let values = keys.map(|key| read(key.value, &key.easing));
            let values = values.collect::<Result<Vec<_>>>()?;
            let Some(time) = self.time else { continue };
            let first = &track.keys[0].time;
            let mut apply = |local: &ExactTime, start: &ExactTime, weight: f64| -> Result<()> {
                if layers.covered(start) || weight == 0.0 {
                    return Ok(());
                }
                if let Some((index, progress)) = track.select(Cow::Borrowed(local)) {
                    let value = match progress {
                        None => values[index].clone(),
                        Some(progress) => located(track.keys[index + 1].value, || {
                            interpolate.unwrap()(&values[index], &values[index + 1], progress)
                        })?,
                    };
                    layers.put(start, value, weight);
                }
                Ok(())
            };
            if let Some(action) = &action {
                let fade = ncf_motion::Action::fades(node);
                for (local, start, weight) in
                    action.samples(time, first, &track.end, track.freeze, fade)
                {
                    apply(&local, &start, weight)?;
                }
            } else {
                apply(time, first, 1.0)?;
            }
        }
        layers.finish(|a, b, weight| {
            interpolate.context("no fade for a discrete property")?(a, b, weight)
        })
    }
}

/// The same value from tracks that were read before. `now` is `None` if there
/// is no time, and then nothing moves.
fn counted<'n, 't, T>(
    tracks: impl Iterator<Item = &'t Counted>,
    now: Option<Now>,
    (owner, kind): (Node<'n, 'n>, Kind),
    base: T,
    read: impl Fn(Node<'n, 'n>, &Easing) -> Result<T>,
    interpolate: Option<Interpolation<T>>,
) -> Result<T> {
    let mut value = base;
    let mut latest: Option<&Counted> = None;
    for it in tracks {
        let keys = &it.track.keys;
        let node = |index: usize| {
            let key = owner.document().get_node(keys[index].value);
            key.expect("the tracks belong to this document")
        };
        let read = |index: usize| read(node(index), &keys[index].easing);
        // A mistake in any key counts, also in one that is never reached.
        if !it.is(kind) {
            for index in 0..keys.len() {
                read(index)?;
            }
            it.know(kind);
        }
        let covered = latest.is_some_and(|latest| it.starts_before(latest));
        let Some(now) = now.filter(|_| !covered) else {
            continue;
        };
        if let Some((index, progress)) = it.select(now) {
            value = match progress {
                None => read(index)?,
                Some(progress) => {
                    let (left, right) = (read(index)?, read(index + 1)?);
                    located(node(index + 1), || {
                        interpolate.unwrap()(&left, &right, progress)
                    })?
                }
            };
            latest = Some(it);
        }
    }
    Ok(value)
}

pub(super) fn valid_scalar(owner: &str, name: &str, value: f64) -> bool {
    match name {
        "opacity" | "offset" | "size-variation" => (0.0..=1.0).contains(&value),
        "angle-variation" => value >= 0.0,
        "font-size" | "line-height" | "inline-size" | "zoom" | "meters-per-unit" | "clip-near"
        | "clip-far" | "focal-length-mm" | "sensor-width-mm" | "focus-distance" | "spacing" => {
            value > 0.0
        }
        "skew-x" => value > -90.0 && value < 90.0,
        "stroke-miterlimit" => value >= 1.0,
        "r" | "rx" | "ry" if owner == "gradient" => value > 0.0,
        "width"
        | "height"
        | "r"
        | "rx"
        | "ry"
        | "gain"
        | "f-stop"
        | "stroke-width"
        | "sigma"
        | "corner-radius"
        | "corner-top-left-radius"
        | "corner-top-right-radius"
        | "corner-bottom-left-radius"
        | "corner-bottom-right-radius" => value >= 0.0,
        _ => true,
    }
}

pub(super) fn parse_colour(raw: &str) -> Result<[f64; 4]> {
    ensure!(raw.len() == 9, "expected #RRGGBBAA, got {raw:?}");
    let colour =
        Colour::from_hex(raw).with_context(|| format!("expected #RRGGBBAA, got {raw:?}"))?;
    let [r, g, b] = colour.rgb;
    Ok([r, g, b, colour.alpha].map(|byte| f64::from(byte) / 255.0))
}

fn linear(a: f64, b: f64, progress: f64) -> f64 {
    if a.is_sign_positive() == b.is_sign_positive() {
        a + (b - a) * progress
    } else {
        a * (1.0 - progress) + b * progress
    }
}
