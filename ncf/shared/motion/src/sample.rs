//! Time remains rational through nesting, key selection and repeat boundaries.
//! Only the interpolation of a visual property uses floating point.
use crate::xml::UnqualifiedAttributes;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive};
use roxmltree::Node;
use std::fmt::Display;

pub(crate) mod action;
pub(crate) mod constraint;
mod corrective;
mod geometry;
pub(crate) mod ik;
pub(crate) mod memo;
pub(crate) mod morph;
pub(crate) mod parameter;
pub(crate) mod physics;
pub(crate) mod pose;
pub(crate) mod spring;

pub type Time = BigRational;
type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Debug)]
pub struct Sample {
    pub time: Option<Time>,
    pub rate: Option<Time>,
    /// Spring states shared by the samples of one document, and whether springs apply.
    pub(crate) springs: spring::Springs,
    /// Bindings and inverse rest maps computed once per source document.
    pub(crate) skins: std::rc::Rc<crate::skin::Skins>,
}

fn integer(s: &str) -> Result<BigInt> {
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("expected an integer, got {s:?}"));
    }
    s.parse::<BigInt>()
        .map_err(|_| format!("expected an integer, got {s:?}"))
}

fn ratio(s: &str) -> Result<Time> {
    if let Some((numerator, denominator)) = s.split_once('/') {
        let denominator = integer(denominator)?;
        if !denominator.is_positive() {
            return Err("a time denominator must be positive".into());
        }
        Ok(Time::new(integer(numerator)?, denominator))
    } else {
        integer(s).map(Time::from_integer)
    }
}

pub fn rate(s: &str) -> Result<Time> {
    let value = ratio(s)?;
    if !value.is_positive() {
        return Err("frame-rate must be positive".into());
    }
    Ok(value)
}

pub fn frame_time(s: &str, rate: &Time) -> Result<Time> {
    if !rate.is_positive() {
        return Err("frame-rate must be positive".into());
    }
    Ok(Time::from_integer(integer(s)?) / rate)
}

pub fn seconds(s: &str) -> Result<Time> {
    let number = s
        .strip_suffix('s')
        .ok_or_else(|| format!("expected seconds with s suffix, got {s:?}"))?;
    let unsigned = number.strip_prefix(['+', '-']).unwrap_or(number);
    if let Some((whole, fraction)) = unsigned.split_once('.') {
        if whole.is_empty() && fraction.is_empty()
            || !whole
                .bytes()
                .chain(fraction.bytes())
                .all(|b| b.is_ascii_digit())
        {
            return Err(format!("invalid decimal time {s:?}"));
        }
        let digits =
            u32::try_from(fraction.len()).map_err(|_| "time has too many decimal digits")?;
        let mut numerator = integer(&format!("{whole}{fraction}"))?;
        if number.starts_with('-') {
            numerator = -numerator;
        }
        return Ok(Time::new(numerator, BigInt::from(10).pow(digits)));
    }
    ratio(number)
}

fn at(node: Node, message: impl Display) -> String {
    let pos = node.document().text_pos_at(node.range().start);
    format!(
        "{}:{} <{}>: {message}",
        pos.row,
        pos.col,
        node.tag_name().name()
    )
}

fn finite(s: &str) -> Result<f64> {
    s.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| format!("expected a finite decimal, got {s:?}"))
}

fn valid_scalar(owner: Node, name: &str, v: f64) -> bool {
    match (owner.tag_name().name(), name) {
        (_, "opacity" | "offset" | "size-variation") => (0.0..=1.0).contains(&v),
        ("brush", "angle-variation") => v >= 0.0,
        (_, "font-size" | "line-height" | "inline-size")
        | ("gradient", "r" | "rx" | "ry")
        | ("brush", "spacing") => v > 0.0,
        (_, "r" | "rx" | "ry" | "width" | "height" | "stroke-width" | "gain" | "sigma") => v >= 0.0,
        (
            "rect",
            "corner-radius"
            | "corner-top-left-radius"
            | "corner-top-right-radius"
            | "corner-bottom-right-radius"
            | "corner-bottom-left-radius",
        ) => v >= 0.0,
        (_, "skew-x") => v > -90.0 && v < 90.0,
        ("stroke", "stroke-miterlimit") => v >= 1.0,
        _ => true,
    }
}

fn parse_color(s: &str) -> Result<[f64; 4]> {
    let hex = s
        .strip_prefix('#')
        .filter(|s| s.len() == 8 && s.bytes().all(|b| b.is_ascii_hexdigit()));
    let hex = hex.ok_or_else(|| format!("expected #RRGGBBAA, got {s:?}"))?;
    let mut color = [0.0; 4];
    for (index, channel) in color.iter_mut().enumerate() {
        let start = index * 2;
        let byte = u8::from_str_radix(&hex[start..start + 2], 16)
            .map_err(|_| format!("invalid color {s:?}"))?;
        *channel = f64::from(byte) / 255.0;
    }
    Ok(color)
}

fn lerp(a: f64, b: f64, u: f64) -> f64 {
    // Opposite-signed extreme finite endpoints can overflow b - a.
    if a.is_sign_positive() == b.is_sign_positive() {
        a + (b - a) * u
    } else {
        a * (1.0 - u) + b * u
    }
}

/// (t − a) / (b − a). Spring replay evaluates the same segment on many
/// adjacent steps. The two subtractions have a common denominator, so the
/// usual small addresses need no heap-allocated intermediates or reduction.
/// Only divide directly when both integers convert exactly to binary64.
fn interval_fraction(t: &Time, a: &Time, b: &Time) -> Option<f64> {
    fn small(t: &Time) -> Option<(i128, i128)> {
        Some((t.numer().to_i64()?.into(), t.denom().to_i64()?.into()))
    }
    if let (Some((n, d)), Some((x, y)), Some((p, q))) = (small(t), small(a), small(b))
        && let Some(num) = (n * y - x * d).checked_mul(q)
        && let Some(den) = (p * y - x * q).checked_mul(d)
        && den <= 1 << f64::MANTISSA_DIGITS
    {
        // The selected segment guarantees 0 <= num < den. Differences
        // of products of i64 numerators and positive i64 denominators fit i128.
        return Some(num as f64 / den as f64);
    }
    ((t - a) / (b - a)).to_f64()
}

#[derive(Clone, Copy)]
pub(crate) enum Ease {
    Hold,
    Linear,
    Spline([f64; 4]),
}

impl Ease {
    fn parse(key: Node, continuous: bool) -> Result<Self> {
        let ease = key
            .unqualified_attribute("ease")
            .ok_or("missing outgoing ease")?;
        let controls = key.unqualified_attribute("keySplines");
        if ease != "spline" && controls.is_some() {
            return Err("only spline easing accepts keySplines".into());
        }
        match ease {
            "hold" => Ok(Self::Hold),
            "linear" if continuous => Ok(Self::Linear),
            "spline" if continuous => {
                let values = controls
                    .ok_or("missing keySplines")?
                    .split_ascii_whitespace()
                    .map(finite)
                    .collect::<Result<Vec<_>>>()?;
                let tuple: [f64; 4] = values
                    .try_into()
                    .map_err(|_| "expected four keySplines controls")?;
                if !tuple.iter().all(|v| (0.0..=1.0).contains(v)) {
                    return Err("keySplines controls must lie between zero and one".into());
                }
                Ok(Self::Spline(tuple))
            }
            "linear" | "spline" => Err("a discrete value requires hold easing".into()),
            _ => Err(format!("unknown easing {ease:?}")),
        }
    }

    fn fraction(self, u: f64) -> f64 {
        let Self::Spline([x1, y1, x2, y2]) = self else {
            return u;
        };
        if u == 0.0 || u == 1.0 || (x1 == y1 && x2 == y2) {
            return u;
        }
        let cubic = |t: f64, a: f64, b: f64| {
            let s = 1.0 - t;
            3.0 * s * s * t * a + 3.0 * s * t * t * b + t * t * t
        };
        let mut lo = 0.0;
        let mut hi = 1.0;
        for _ in 0..64 {
            let mid = (lo + hi) * 0.5;
            let x = cubic(mid, x1, x2);
            // At a vertical tangent, neighboring parameters can round
            // to the same x. Keep an exact hit, as the native reader does.
            if x == u {
                return cubic(mid, y1, y2);
            } else if x < u {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        cubic((lo + hi) * 0.5, y1, y2)
    }
}

struct Key<T> {
    time: Time,
    value: T,
    ease: Ease,
}

type Interpolate<T> = fn(&T, &T, f64) -> T;

/// A checked track's key times, outgoing eases and key nodes, in order.
pub(crate) type Schedule = std::rc::Rc<Vec<(Time, Ease, roxmltree::NodeId)>>;

impl Sample {
    pub fn placement_time(&self, value: &str) -> Result<Time> {
        if let Some(frames) = value.strip_suffix('f') {
            return frame_time(
                frames,
                self.rate.as_ref().ok_or("placement needs a frame-rate")?,
            );
        }
        seconds(value)
    }

    fn key_time(&self, key: Node) -> Result<Time> {
        match (
            key.unqualified_attribute("frame"),
            key.unqualified_attribute("time"),
        ) {
            (Some(frame), None) => frame_time(
                frame,
                self.rate.as_ref().ok_or("frame key needs a frame-rate")?,
            ),
            (None, Some(time)) => seconds(time),
            _ => Err("a key needs exactly one frame or time address".into()),
        }
    }

    fn property<'a, 'input, T: Clone>(
        &self,
        owner: Node<'a, 'input>,
        name: &str,
        base: T,
        parse: impl Fn(&str, Node<'a, 'input>) -> Result<T>,
        interpolate: Option<Interpolate<T>>,
        compatible: fn(&T, &T) -> bool,
    ) -> Result<T> {
        let mut layers = action::Layers::new(base);
        for track in self.tracks(owner, name, false) {
            if self.rate.is_none() {
                return Err(at(track, "a timed scene must declare a frame-rate"));
            }
            let repeats = action::repeats(track).map_err(|e| at(track, e))?;
            let freeze = action::read_fill(track).map_err(|e| at(track, e))?;
            // A track's key times and eases are read once per document and value type, after
            // every key has been checked; a later sample parses only the keys it blends.
            // The key names the track by its place in the text, since one cache serves one text.
            let cache_key = (
                track.id(),
                track.range().start,
                track.document().input_text().len(),
                std::any::type_name::<T>(),
            );
            let cached = self.springs.tracks.borrow().get(&cache_key).cloned();
            let schedule = match cached {
                Some(schedule) => schedule,
                None => {
                    let mut children = track.children().filter(Node::is_element).peekable();
                    let mut keys: Vec<Key<T>> = Vec::new();
                    while let Some(key) = children.next() {
                        if !key.has_tag_name("key") {
                            return Err(at(key, "expected a key inside animate"));
                        }
                        let time = self.key_time(key).map_err(|e| at(key, e))?;
                        if let Some(previous) = keys.last()
                            && time <= previous.time
                        {
                            return Err(at(
                                key,
                                format!(
                                    "key time {time}s must follow the preceding key at {}s",
                                    previous.time
                                ),
                            ));
                        }
                        let raw = key
                            .unqualified_attribute("value")
                            .ok_or_else(|| at(key, "missing value"))?;
                        let value = parse(raw, key).map_err(|e| at(key, format!("{name}: {e}")))?;
                        if let Some(previous) = keys.last()
                            && !matches!(previous.ease, Ease::Hold)
                            && !compatible(&previous.value, &value)
                        {
                            let reason = if name == "f-stop" {
                                "a segment between zero and positive f-stop values requires hold"
                            } else {
                                "continuous keys need matching structure"
                            };
                            return Err(at(key, format!("{name}: {reason}")));
                        }
                        let ease = if children.peek().is_some() {
                            Ease::parse(key, interpolate.is_some()).map_err(|e| at(key, e))?
                        } else {
                            if key.has_unqualified_attribute("ease")
                                || key.has_unqualified_attribute("keySplines")
                            {
                                return Err(at(key, "the last key has no outgoing segment"));
                            }
                            Ease::Hold
                        };
                        keys.push(Key { time, value, ease });
                    }
                    if keys.len() < 2 {
                        return Err(at(track, "an animation needs at least two keys"));
                    }
                    let schedule: Schedule = std::rc::Rc::new(
                        keys.iter()
                            .zip(track.children().filter(Node::is_element))
                            .map(|(key, node)| (key.time.clone(), key.ease, node.id()))
                            .collect(),
                    );
                    self.springs
                        .tracks
                        .borrow_mut()
                        .insert(cache_key, schedule.clone());
                    schedule
                }
            };
            let value_of = |index: usize| -> Result<T> {
                let key = track
                    .document()
                    .get_node(schedule[index].2)
                    .expect("a cached key is in its document");
                let raw = key.unqualified_attribute("value").unwrap_or("");
                parse(raw, key).map_err(|e| at(key, format!("{name}: {e}")))
            };
            let Some(time) = &self.time else { continue };
            let first = &schedule[0].0;
            let last = schedule.len() - 1;
            let mut apply = |time: &Time, start: &Time, weight: f64| -> Result<()> {
                if time < first || layers.covered(start) || weight == 0.0 {
                    return Ok(());
                }
                // During the first pass the sample clock already is the track clock.
                // Only a repeated pass needs a rational remainder.
                let repeated;
                let q = if time < &schedule[last].0 {
                    time
                } else {
                    let duration = &schedule[last].0 - first;
                    let elapsed = time - first;
                    if elapsed >= &duration * &repeats {
                        if freeze {
                            layers.put(start, value_of(last)?, weight);
                        }
                        return Ok(());
                    }
                    repeated = first + elapsed % duration;
                    &repeated
                };
                let right = schedule.partition_point(|key| &key.0 <= q);
                let (left_time, left_ease, _) = &schedule[right - 1];
                let value = if matches!(left_ease, Ease::Hold) || q == left_time {
                    value_of(right - 1)?
                } else {
                    let next_time = &schedule[right].0;
                    let u = interval_fraction(q, left_time, next_time)
                        .ok_or_else(|| at(track, "interval fraction cannot be represented"))?;
                    let blend =
                        interpolate.ok_or_else(|| at(track, "missing interpolation rule"))?;
                    blend(
                        &value_of(right - 1)?,
                        &value_of(right)?,
                        left_ease.fraction(u),
                    )
                };
                layers.put(start, value, weight);
                Ok(())
            };
            if let Some(action) = self
                .springs
                .memo
                .as_ref()
                .and_then(|m| m.actions.get(&track.id()))
            {
                let end = first + (&schedule[last].0 - first) * &repeats;
                let fade = action::Action::fades(track);
                for (local, start, weight) in action.samples(time, first, &end, freeze, fade) {
                    apply(&local, &start, weight)?;
                }
            } else {
                apply(time, first, 1.0)?;
            }
        }
        layers.finish(|a, b, weight| {
            let blend = interpolate.ok_or_else(|| at(owner, "no fade for a discrete property"))?;
            Ok(blend(a, b, weight))
        })
    }

    pub fn scalar(&self, owner: Node, name: &str, default: Option<f64>) -> Result<f64> {
        self.scalar_checked(owner, name, default, |v| valid_scalar(owner, name, v))
    }

    /// A malformed locator value is recoverable at the sample that uses it.
    /// Keep it on the track until selection, so a bad future key does not
    /// displace an otherwise valid attachment today. Structural track errors
    /// still reject the animation.
    pub fn locator_number(&self, owner: Node, name: &str, base: &str) -> Result<Result<f64>> {
        let number = |raw: &str| {
            finite(raw).map_err(|_| format!(r#"{name}="{raw}" is not a finite number"#))
        };
        if let Ok(value) = number(base)
            && let Some(blended) = self.morphed_scalar(owner, name, value, &|_| true)?
        {
            return Ok(Ok(blended));
        }
        self.property(
            owner,
            name,
            number(base),
            |key, _| Ok(number(key)),
            Some(|a, b, u| {
                Ok(lerp(
                    *a.as_ref().map_err(Clone::clone)?,
                    *b.as_ref().map_err(Clone::clone)?,
                    u,
                ))
            }),
            |_, _| true,
        )
    }

    pub fn scalar_checked(
        &self,
        owner: Node,
        name: &str,
        default: Option<f64>,
        valid: impl Fn(f64) -> bool,
    ) -> Result<f64> {
        self.scalar_track(owner, name, default, valid, |_, _| true)
    }

    pub fn spatial_scalar(
        &self,
        owner: Node,
        name: &str,
        default: f64,
        valid: impl Fn(f64) -> bool,
    ) -> Result<f64> {
        let compatible: fn(&f64, &f64) -> bool = if name == "f-stop" {
            |a, b| (*a == 0.0) == (*b == 0.0)
        } else {
            |_, _| true
        };
        let value = self.scalar_track(owner, name, Some(default), &valid, compatible)?;
        if value.is_finite() && valid(value) {
            Ok(value)
        } else {
            Err(at(owner, format!("invalid sampled {name} value {value}")))
        }
    }

    /// A scalar after its tracks or targets and, for a group's `rotate`, its chain's turn and
    /// its spring's swing.
    fn scalar_track(
        &self,
        owner: Node,
        name: &str,
        default: Option<f64>,
        valid: impl Fn(f64) -> bool,
        compatible: fn(&f64, &f64) -> bool,
    ) -> Result<f64> {
        let keyed = self.keyed_track(owner, name, default, valid, compatible)?;
        if let Some(binding) = self
            .springs
            .memo
            .as_ref()
            .and_then(|m| m.constraints.get(&owner.id()))
            && binding.affects(name)
        {
            return self.constrained(owner, binding, name, keyed);
        }
        if name != "rotate" {
            return Ok(keyed);
        }
        let kinematic = match self.ik_turn(owner)? {
            Some(turn) => keyed + turn,
            None => keyed,
        };
        Ok(match self.spring_turn(owner)? {
            Some(swing) => kinematic + swing,
            None => kinematic,
        })
    }

    /// A group's `rotate` after keys and IK chains, before its own spring.
    fn kinematic_rotate(&self, owner: Node) -> Result<f64> {
        let keyed = self.keyed_scalar(owner, "rotate", Some(0.0))?;
        Ok(match self.ik_turn(owner)? {
            Some(turn) => keyed + turn,
            None => keyed,
        })
    }

    /// A scalar before IK: the keyed pose that a chain starts from.
    fn keyed_scalar(&self, owner: Node, name: &str, default: Option<f64>) -> Result<f64> {
        self.keyed_track(owner, name, default, |_| true, |_, _| true)
    }

    fn keyed_track(
        &self,
        owner: Node,
        name: &str,
        default: Option<f64>,
        valid: impl Fn(f64) -> bool,
        compatible: fn(&f64, &f64) -> bool,
    ) -> Result<f64> {
        let validate = |v: f64| {
            if v.is_finite() && valid(v) {
                Ok(v)
            } else {
                Err(format!("invalid {name} value {v}"))
            }
        };
        let parse = |s: &str| validate(finite(s)?);
        let base = match owner.unqualified_attribute(name) {
            Some(s) => parse(s).map_err(|e| at(owner, e))?,
            None => validate(default.ok_or_else(|| at(owner, format!("missing {name}")))?)
                .map_err(|e| at(owner, e))?,
        };
        if let Some(blended) = self.morphed_scalar(owner, name, base, &valid)? {
            return Ok(blended);
        }
        self.property(
            owner,
            name,
            base,
            |s, _| parse(s),
            Some(|a, b, u| lerp(*a, *b, u)),
            compatible,
        )
    }

    pub fn color(&self, owner: Node, name: &str) -> Result<[f64; 4]> {
        let base = match owner.unqualified_attribute(name) {
            Some(raw) => parse_color(raw).map_err(|e| at(owner, e))?,
            None if owner.has_tag_name("scene") && name == "background" => [0.0; 4],
            None => return Err(at(owner, format!("missing {name}"))),
        };
        self.property(
            owner,
            name,
            base,
            |s, _| parse_color(s),
            Some(|a, b, u| std::array::from_fn(|i| lerp(a[i], b[i], u))),
            |_, _| true,
        )
    }

    pub fn string(&self, owner: Node, name: &str, base: &str) -> Result<String> {
        self.discrete(owner, name, base, |s| Ok(s.to_owned()))
    }

    /// A removed track restores the actual base, including its absence.
    /// In particular, a missing list and an explicitly empty list differ.
    pub fn optional_string(&self, owner: Node, name: &str) -> Result<Option<String>> {
        self.property(
            owner,
            name,
            owner.unqualified_attribute(name).map(str::to_owned),
            |raw, _| Ok(Some(raw.to_owned())),
            None,
            |_, _| true,
        )
    }

    pub fn sampled_copy<'a, 'input>(
        &self,
        owner: Node<'a, 'input>,
    ) -> Result<Option<(&'a str, Node<'a, 'input>)>> {
        self.property(
            owner,
            "value",
            owner
                .unqualified_attribute("value")
                .map(|value| (value, owner)),
            |_, key| Ok(key.unqualified_attribute("value").map(|value| (value, key))),
            None,
            |_, _| true,
        )
    }

    pub fn discrete<T: Clone>(
        &self,
        owner: Node,
        name: &str,
        default: &str,
        parse: impl Fn(&str) -> Result<T>,
    ) -> Result<T> {
        let base = parse(owner.unqualified_attribute(name).unwrap_or(default))?;
        self.property(owner, name, base, |s, _| parse(s), None, |_, _| true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use roxmltree::Document;

    fn sample(t: &str) -> Sample {
        Sample {
            time: Some(seconds(t).unwrap()),
            rate: Some(rate("24").unwrap()),
            ..Sample::base(None)
        }
    }

    #[test]
    fn small_and_extreme_intervals_match_exact_rational_interpolation() {
        for [a, t, b] in [
            ["-9/7s", "-1/12s", "11/3s"],
            ["0s", "1/240s", "7/30s"],
            ["97.333333s", "23361/240s", "97.760416s"],
            ["1/3s", "1/3s", "2s"],
            ["0s", "9007199254740991s", "9007199254740992s"],
            ["0s", "9007199254740992s", "9007199254740993s"],
            ["-9223372036854775808s", "1/9223372036854775807s", "9/11s"],
            [
                "1/9000000000000000001s",
                "7/9000000000000000007s",
                "11/9000000000000000011s",
            ],
            ["0s", "1s", "99999999999999999999999999s"],
        ] {
            let [a, t, b] = [a, t, b].map(|s| seconds(s).unwrap());
            let expected = ((&t - &a) / (&b - &a)).to_f64();
            assert_eq!(interval_fraction(&t, &a, &b), expected);
        }
    }

    #[test]
    fn a_cached_track_gives_what_a_fresh_parse_gives() {
        let doc = Document::parse(
            r#"<shape><animate attributeName="opacity" fill="freeze"><key frame="0" value="0" ease="linear"/><key frame="12" value="1" ease="hold"/><key frame="24" value="0.25"/></animate></shape>"#,
        )
        .unwrap();
        let shape = doc.root_element();
        let shared = sample("0.25s");
        for (t, want) in [("0.25s", 0.5), ("0.75s", 1.0), ("2s", 0.25), ("0.25s", 0.5)] {
            let mut at = sample(t);
            at.springs = shared.springs.clone();
            assert_eq!(at.scalar(shape, "opacity", Some(1.0)).unwrap(), want);
            assert_eq!(sample(t).scalar(shape, "opacity", Some(1.0)).unwrap(), want);
        }
        assert_eq!(shared.springs.tracks.borrow().len(), 1);
        // A track that fails its checks is not cached, and fails again.
        let bad = Document::parse(
            r#"<shape><animate attributeName="opacity"><key frame="6" value="0" ease="linear"/><key frame="3" value="1"/></animate></shape>"#,
        )
        .unwrap();
        for _ in 0..2 {
            assert!(
                shared
                    .scalar(bad.root_element(), "opacity", Some(1.0))
                    .is_err()
            );
        }
    }

    #[test]
    fn clocks_keep_fractional_frames_and_signed_seconds() {
        let ntsc = rate("30000/1001").unwrap();
        let first = frame_time("1", &ntsc).unwrap();
        assert_eq!(first, seconds("1001/30000s").unwrap());
        assert_eq!(
            first + seconds("-.250s").unwrap(),
            seconds("-6499/30000s").unwrap()
        );
        for bad in ["1_2s", "1e3s", ".s", "1/0s", "1/-2s", "1", "1.2.3s"] {
            assert!(seconds(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn release_exposes_lower_priority_track_at_exact_end() {
        let doc = Document::parse(
            r#"<shape>
          <animate attributeName="translate-x" fill="freeze" repeatCount="2">
            <key frame="0" value="10" ease="linear"/><key time="1s" value="34"/>
          </animate>
          <animate attributeName="translate-x">
            <key frame="12" value="90" ease="hold"/><key frame="18" value="91"/>
          </animate></shape>"#,
        )
        .unwrap();
        let owner = doc.root_element();
        for (t, value) in [
            ("-1s", 0.),
            ("1/4s", 16.),
            ("1/2s", 90.),
            ("3/4s", 28.),
            ("1s", 10.),
            ("2s", 34.),
            ("1/4s", 16.),
        ] {
            assert_eq!(
                sample(t).scalar(owner, "translate-x", Some(0.)).unwrap(),
                value,
                "{t}"
            );
        }
    }

    #[test]
    fn vertical_spline_tangent_lands_on_the_exact_phase_period() {
        let doc = Document::parse(
            r#"<brush>
                <animate attributeName="phase">
                    <key frame="0" value="0" ease="spline" keySplines="1 0 0 1"/>
                    <key frame="10" value="200"/>
                </animate>
            </brush>"#,
        )
        .unwrap();
        let phase = sample("5/24s")
            .scalar(doc.root_element(), "phase", Some(0.))
            .unwrap();
        // A slight undershoot hides the entering copy at spacing 100.
        assert_eq!(phase, 100.);
    }

    #[test]
    fn color_keys_use_straight_channels_and_spline_eases_time() {
        let doc = Document::parse(
            r##"<solid color="#FF000000">
          <animate attributeName="color" fill="freeze">
            <key frame="0" value="#FF000000" ease="spline" keySplines="0 0 1 0"/>
            <key frame="24" value="#0000FFFF"/>
          </animate></solid>"##,
        )
        .unwrap();
        let value = sample("0.5s").color(doc.root_element(), "color").unwrap();
        // Parametric t = 0.5 gives x = 0.5, y = 0.125.
        assert_eq!(value, [0.875, 0., 0.125, 0.125]);
        assert!(parse_color("#+0FFFFFF").is_err());
    }

    #[test]
    fn base_checks_invalid_and_coincident_keys() {
        let base = Sample {
            time: None,
            rate: Some(rate("24").unwrap()),
            ..Sample::base(None)
        };
        let xml = r#"<shape opacity="1"><animate attributeName="opacity">
            <key time=".5s" value="0" ease="linear"/>
            <key frame="12" value="1"/>
        </animate></shape>"#;
        let doc = Document::parse(xml).unwrap();
        assert!(
            base.scalar(doc.root_element(), "opacity", None)
                .unwrap_err()
                .contains("3:13 <key>")
        );
        let invalid = xml.replace("frame=\"12\" value=\"1\"", "frame=\"24\" value=\"1.5\"");
        let doc = Document::parse(&invalid).unwrap();
        assert!(
            base.scalar(doc.root_element(), "opacity", None)
                .unwrap_err()
                .contains("invalid opacity")
        );
    }

    #[test]
    fn hold_replaces_a_leaf_string_and_uses_declaration_order_for_equal_starts() {
        let doc = Document::parse(
            r#"<span>base<animate attributeName="value" fill="freeze">
          <key frame="0" value="first" ease="hold"/><key frame="24" value="first-final"/>
        </animate><animate attributeName="value">
          <key time="0s" value="second" ease="hold"/><key time="1s" value="second-final"/>
        </animate></span>"#,
        )
        .unwrap();
        let span = doc.root_element();
        assert_eq!(sample("-1s").string(span, "value", "base").unwrap(), "base");
        assert_eq!(
            sample("0s").string(span, "value", "base").unwrap(),
            "second"
        );
        assert_eq!(
            sample("1s").string(span, "value", "base").unwrap(),
            "first-final"
        );
    }
}
