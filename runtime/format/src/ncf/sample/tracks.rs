//! The animations of a document, read once.
//!
//! A [`Sample`] without them reads all keys of a track for each value that it
//! is asked for. That is fine for a question now and then. A film asks for the
//! same thousands of keys in every frame.
//!
//! [`Sample`]: super::Sample
use super::{ExactTime, FrameRate, Key, Position, Track, UnqualifiedAttributes, finite, linear};
use num_rational::Ratio;
use num_traits::ToPrimitive;
use roxmltree::{Document, Node, NodeId};
use std::{
    fmt,
    sync::{
        OnceLock,
        atomic::{AtomicU8, Ordering},
    },
};

/// What animates the elements of one document. It answers for that one only.
pub struct Tracks {
    /// Where the text of the document is. Another one has other nodes with the
    /// same numbers.
    text: usize,
    /// By the number of each node: where its animations begin, counted from 1.
    first: Vec<u32>,
    /// Those of an element follow each other as they do in the document.
    animations: Vec<Animation>,
}

struct Animation {
    owner: NodeId,
    name: Box<str>,
    /// `None` if it has to be read anew each time: it has a mistake, an action
    /// plays it, or its times have no common unit that is coarse enough.
    track: Option<Counted>,
}

/// A track whose times are whole numbers of a unit.
pub(super) struct Counted {
    /// Each key says which node it is.
    pub(super) track: Track<NodeId, i64>,
    /// So many of them are a second.
    unit: i64,
    /// The [kinds](Kind) of values that all of its keys are known to have.
    known: AtomicU8,
    /// What the keys say, if they are numbers and somebody asked for one.
    numbers: OnceLock<Box<[f64]>>,
}

/// What the keys of a track say. It decides how a value is read, so all of them
/// have to be tried only once for each kind.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Number = 1,
    Color = 2,
    Points = 4,
    Path = 8,
    /// Any text will do.
    Text = 16,
    /// The caller has rules of its own, which can be others each time. So the
    /// keys are tried each time, too.
    Other = 0,
}

/// Whole numbers up to here have exact differences and products, and are exact
/// as an `f64`.
const LARGEST: i64 = 1 << 52;

impl Tracks {
    /// Read a document whose frames have this rate.
    pub fn read(document: &Document<'_>, rate: Option<&FrameRate>) -> Self {
        let mut tracks = Self {
            text: text(document),
            first: Vec::new(),
            animations: Vec::new(),
        };
        for owner in document.descendants() {
            let id = owner.id();
            let animations = owner.children().filter(|node| node.has_tag_name("animate"));
            for node in animations {
                let Some(name) = node.unqualified_attribute("attributeName") else {
                    continue;
                };
                if tracks.first.len() <= id.get_usize() {
                    tracks.first.resize(id.get_usize() + 1, 0);
                }
                tracks.animations.push(Animation {
                    owner: id,
                    name: name.into(),
                    track: rate.and_then(|rate| Counted::read(node, rate)),
                });
                if tracks.first[id.get_usize()] == 0 {
                    tracks.first[id.get_usize()] = tracks.animations.len() as u32;
                }
            }
        }
        tracks.animations.shrink_to_fit();
        tracks
    }

    fn of(&self, owner: Node<'_, '_>, name: &str) -> impl Iterator<Item = &Animation> {
        debug_assert_eq!(self.text, text(owner.document()), "another document");
        let owner = owner.id();
        let first = self.first.get(owner.get_usize()).copied().unwrap_or(0);
        // Most elements have none, and then there is nothing to look at.
        let from = (first as usize).checked_sub(1);
        let animations = from.map_or(&[][..], |from| &self.animations[from..]);
        (animations.iter())
            .take_while(move |it| it.owner == owner)
            .filter(move |it| &*it.name == name)
    }

    /// Whether anything animates a property of an element.
    pub fn animates(&self, owner: Node<'_, '_>, name: &str) -> bool {
        self.of(owner, name).next().is_some()
    }

    /// The only track of a property.
    fn only(&self, owner: Node<'_, '_>, name: &str) -> Option<&Counted> {
        let mut all = self.of(owner, name);
        let only = all.next()?.track.as_ref()?;
        all.next().is_none().then_some(only)
    }

    /// The number that a track gives a property now, if it does and its numbers
    /// are kept.
    pub(super) fn number(&self, owner: Node<'_, '_>, name: &str, time: &ExactTime) -> Option<f64> {
        let track = self.only(owner, name)?;
        let numbers = track.numbers.get()?;
        let (index, progress) = track.select(Now::at(time)?)?;
        Some(match progress {
            None => numbers[index],
            Some(progress) => linear(numbers[index], numbers[index + 1], progress),
        })
    }

    /// Keep the numbers of a track, if all of its keys and the element itself
    /// are known to say one.
    pub(super) fn keep_numbers(&self, owner: Node<'_, '_>, name: &str) {
        let is_new = |it: &&Counted| it.is(Kind::Number) && it.numbers.get().is_none();
        let Some(track) = self.only(owner, name).filter(is_new) else {
            return;
        };
        let number = |key: &Key<NodeId, i64>| {
            let key = owner.document().get_node(key.value)?;
            finite(key.unqualified_attribute("value")?).ok()
        };
        if let Some(numbers) = track.track.keys.iter().map(number).collect() {
            // If somebody else was faster, they are the same.
            let _ = track.numbers.set(numbers);
        }
    }

    /// Everything that animates a property, in the order of the document.
    /// `None` if some of that has to be read anew.
    pub(super) fn counted(
        &self,
        owner: Node<'_, '_>,
        name: &str,
    ) -> Option<impl Iterator<Item = &Counted>> {
        let all = || self.of(owner, name);
        all()
            .all(|it| it.track.is_some())
            .then(|| all().filter_map(|it| it.track.as_ref()))
    }
}

fn text(document: &Document<'_>) -> usize {
    document.input_text().as_ptr().addr()
}

impl fmt::Debug for Tracks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Tracks({})", self.animations.len())
    }
}

impl Counted {
    fn read(node: Node<'_, '_>, rate: &FrameRate) -> Option<Self> {
        let (track, action) = Track::from_node(node, rate).ok()?;
        if action.is_some() {
            return None;
        }
        let mut unit = 1_i64;
        for time in track.keys.iter().map(|key| &key.time) {
            let (_, finer) = Ratio::new(unit, time.denom().to_i64()?).into_raw();
            unit = unit.checked_mul(finer)?;
        }
        let count = |time: &ExactTime| {
            let whole = unit / time.denom().to_i64()?;
            let count = time.numer().to_i64()?.checked_mul(whole)?;
            (count.abs() <= LARGEST).then_some(count)
        };
        let key = |key: &Key<Node<'_, '_>>| {
            Some(Key {
                value: key.value.id(),
                time: count(&key.time)?,
                easing: key.easing,
            })
        };
        let keys = track.keys.iter().map(key).collect::<Option<_>>()?;
        let track = Track {
            keys,
            end: count(&track.end)?,
            freeze: track.freeze,
        };
        (unit <= LARGEST).then_some(Self {
            track,
            unit,
            known: AtomicU8::new(0),
            numbers: OnceLock::new(),
        })
    }

    /// The key that counts now, and how far it is on the way to the next one.
    pub(super) fn select(&self, now: Now) -> Option<(usize, Option<f64>)> {
        let [count, of] = [now.count, now.of].map(i128::from);
        let count = count * i128::from(self.unit);
        self.track.select(Between {
            whole: count.div_euclid(of),
            part: count.rem_euclid(of),
            of,
        })
    }

    /// Whether this one starts before another one does.
    pub(super) fn starts_before(&self, other: &Self) -> bool {
        let [this, that] = [self, other].map(|it| i128::from(it.track.keys[0].time));
        this * i128::from(other.unit) < that * i128::from(self.unit)
    }

    /// Whether all keys have been tried for this kind, without a mistake.
    pub(super) fn is(&self, kind: Kind) -> bool {
        self.known.load(Ordering::Relaxed) & kind as u8 != 0
    }

    pub(super) fn know(&self, kind: Kind) {
        self.known.fetch_or(kind as u8, Ordering::Relaxed);
    }
}

/// A time in numbers that are small enough to count with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Now {
    count: i64,
    of: i64,
}

impl Now {
    pub(super) fn at(time: &ExactTime) -> Option<Self> {
        let [count, of] = [time.numer(), time.denom()].map(ToPrimitive::to_i64);
        Some(Self {
            count: count?,
            of: of.filter(|of| *of <= LARGEST)?,
        })
    }
}

/// A moment between two whole numbers of a unit, or on the first of them.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Between {
    whole: i128,
    /// How far it is on the way to the next one: so many parts `of` so many.
    part: i128,
    of: i128,
}

impl Position<i64> for Between {
    fn is_before(&self, time: &i64) -> bool {
        self.whole < i128::from(*time)
    }

    fn is_at(&self, time: &i64) -> bool {
        self.part == 0 && self.whole == i128::from(*time)
    }

    fn repeated(self, start: &i64, last: &i64) -> Self {
        let [start, last] = [start, last].map(|time| i128::from(*time));
        Self {
            whole: start + (self.whole - start) % (last - start),
            ..self
        }
    }

    fn fraction(&self, left: &i64, right: &i64) -> f64 {
        let [left, right] = [left, right].map(|time| i128::from(*time));
        nearest(
            (self.whole - left) * self.of + self.part,
            (right - left) * self.of,
        )
    }
}

/// The `f64` that is nearest to a fraction.
fn nearest(count: i128, of: i128) -> f64 {
    let exact = |(count, of): &(i128, i128)| count.max(of) <= &i128::from(LARGEST);
    let whole = Some((count, of)).filter(exact);
    let reduced = || Some(Ratio::new(count, of).into_raw()).filter(exact);
    match whole.or_else(reduced) {
        // Both are exact, so this rounds only once.
        Some((count, of)) => count as f64 / of as f64,
        None => {
            let fraction = ExactTime::new(count.into(), of.into());
            fraction.to_f64().expect("a fraction of a segment")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Sample;
    use super::*;
    use crate::ncf::{seconds, time::integer};
    use anyhow::Result;

    /// Numbers that look random and are the same in every run.
    struct Dice(u64);

    impl Dice {
        fn below(&mut self, limit: u64) -> u64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
            (self.0 >> 33) % limit
        }

        fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
            from[self.below(from.len() as u64) as usize]
        }
    }

    /// A track with keys at frames, at seconds, or at both.
    fn track(dice: &mut Dice, name: &str, value: &mut dyn FnMut(&mut Dice) -> String) -> String {
        let is_held = matches!(name, "blend-mode");
        let count = 2 + dice.below(4);
        let (mut at, mut keys) = (0, String::new());
        for key in 0..count {
            at += 1 + dice.below(6);
            let time = match dice.below(3) {
                0 => format!("frame=\"{at}\""),
                // A frame of 24 is so many hundredths, with a rest.
                1 => format!("time=\"{}/2400s\"", at * 100 + dice.below(99)),
                _ => format!("time=\"{}/24024s\"", at * 1001),
            };
            let ease = match dice.below(4) {
                _ if key + 1 == count => String::new(),
                0 => "ease=\"hold\"".into(),
                _ if is_held => "ease=\"hold\"".into(),
                1 => format!(
                    "ease=\"spline\" keySplines=\"0.{} 0 0.{} 1\"",
                    dice.below(9),
                    dice.below(9)
                ),
                _ => "ease=\"linear\"".into(),
            };
            let value = value(dice);
            keys += &format!("<key {time} value=\"{value}\" {ease}/>");
        }
        let fill = dice.pick(&["", "fill=\"freeze\""]);
        let repeat = dice.pick(&["", "repeatCount=\"3\""]);
        format!("<animate attributeName=\"{name}\" {fill} {repeat}>{keys}</animate>")
    }

    fn document(dice: &mut Dice) -> String {
        let mut number = |dice: &mut Dice| format!("{}.{}", dice.below(9), dice.below(1000));
        let mut inside = String::new();
        // Some properties have several tracks, and some have none.
        for name in ["translate-x", "translate-x", "rotate", "scale-x"] {
            if dice.below(4) > 0 {
                inside += &track(dice, name, &mut number);
            }
        }
        inside += &track(dice, "blend-mode", &mut |dice| {
            dice.pick(&["normal", "screen", "multiply"]).into()
        });
        let path = track(dice, "d", &mut |dice| {
            format!("M0 {}L{}.5 7Z", dice.below(99), dice.below(99))
        });
        let points = track(dice, "points", &mut |dice| {
            format!("0,{} 5,{}.25", dice.below(99), dice.below(99))
        });
        let color = track(dice, "color", &mut |dice| {
            format!("#{:08X}", dice.below(u64::from(u32::MAX)))
        });
        format!(
            "<scene><group translate-x=\"3\" scale-x=\"0.5\">{inside}</group><path d=\"M0 0L1 7Z\">{path}</path>
            <polyline points=\"0,0 5,5\">{points}</polyline><solid color=\"#00000000\">{color}</solid></scene>"
        )
    }

    /// Everything that the elements of a document say at a time.
    fn all(document: &Document<'_>, sample: Sample<'_>) -> Vec<String> {
        let of = |name: &str| document.descendants().find(|node| node.has_tag_name(name));
        let mut said = Vec::new();
        let group = of("group").unwrap();
        for name in ["translate-x", "rotate", "scale-x", "opacity"] {
            let value = sample.scalar(group, name, Some(1.)).map(f64::to_bits);
            said.push(format!("{name} {value:?}"));
        }
        let (blend, path) = (
            sample.string(group, "blend-mode", "normal"),
            sample.path_data(of("path").unwrap()),
        );
        let points = sample.points(of("polyline").unwrap());
        let color = sample.colour(of("solid").unwrap(), "color");
        said.extend([
            format!("{blend:?}"),
            format!("{path:?}"),
            format!("{points:?}"),
            format!("{color:?}"),
        ]);
        said
    }

    #[test]
    fn keys_that_were_read_before_say_the_same_at_every_time() -> Result<()> {
        let mut dice = Dice(7);
        // Of the last one the keys are out of order, or share no unit.
        for (rate, counts) in [("24", true), ("24000/1001", true), ("1000000007/3", false)] {
            let (count, of) = rate.split_once('/').unwrap_or((rate, "1"));
            let rate = FrameRate::new(integer(count)?, integer(of)?);
            for _ in 0..10 {
                let source = document(&mut dice);
                let document = Document::parse(&source)?;
                let tracks = Tracks::read(&document, Some(&rate));
                assert!(!counts || tracks.animations.iter().all(|it| it.track.is_some()));
                // On the keys, between them, long after them, and at a time that is
                // too fine to count with.
                let mut times: Vec<_> = (0..15)
                    .map(|_| ExactTime::new(dice.below(4000).into(), 2400.into()))
                    .collect();
                let keys = document
                    .descendants()
                    .filter(|node| node.has_tag_name("key"));
                times.extend(keys.map(|key| super::super::key_time(key, &rate).unwrap()));
                times.push(seconds("0.3000000000000000000000000001s")?);
                for time in times.iter().map(Some).chain([None]) {
                    let anew = Sample {
                        time,
                        rate: Some(&rate),
                        tracks: None,
                    };
                    let kept = Sample {
                        tracks: Some(&tracks),
                        ..anew
                    };
                    assert_eq!(
                        all(&document, anew),
                        all(&document, kept),
                        "{time:?} {source}"
                    );
                }
            }
        }
        Ok(())
    }

    #[test]
    fn a_mistake_in_any_key_is_reported_the_same_every_time() -> Result<()> {
        let track = |name: &str, keys: &str| {
            format!("<animate attributeName=\"{name}\" fill=\"freeze\">{keys}</animate>")
        };
        let two = |first: &str, last: &str| {
            format!(
                "<key frame=\"0\" value=\"{first}\" ease=\"linear\"/><key frame=\"9\" value=\"{last}\"/>"
            )
        };
        let rate = FrameRate::from_integer(24.into());
        for inside in [
            // No number, not a possible one, and no key at all.
            track("rotate", &two("1", "x")),
            track("opacity", &two("1", "2")),
            track("rotate", ""),
            // Two keys at a time, and one without a value.
            track(
                "rotate",
                "<key frame=\"1\" value=\"1\" ease=\"hold\"/><key frame=\"1\" value=\"1\"/>",
            ),
            track(
                "rotate",
                "<key frame=\"1\" ease=\"hold\"/><key frame=\"2\" value=\"1\"/>",
            ),
            // It can't change bit by bit.
            track("blend-mode", &two("normal", "screen")),
            // The second track of a property.
            track("rotate", &two("1", "2")) + &track("rotate", &two("1", "x")),
        ] {
            let source = format!(
                "<scene><group>{inside}</group><path d=\"M0 0Z\"/><polyline points=\"0,0\"/>
                <solid color=\"#00000000\"/></scene>"
            );
            let document = Document::parse(&source)?;
            let tracks = Tracks::read(&document, Some(&rate));
            let time = ExactTime::new(1.into(), 100.into());
            let anew = Sample {
                time: Some(&time),
                rate: Some(&rate),
                tracks: None,
            };
            let expected = all(&document, anew);
            assert!(expected.iter().any(|said| said.contains("Err")), "{source}");
            for _ in 0..2 {
                let kept = Sample {
                    tracks: Some(&tracks),
                    ..anew
                };
                assert_eq!(all(&document, kept), expected, "{source}");
            }
        }
        Ok(())
    }

    #[test]
    fn a_fraction_is_rounded_once_however_large_its_numbers_are() {
        let mut dice = Dice(3);
        for bits in [8, 30, 52, 53, 60, 100] {
            for _ in 0..200 {
                let mut number = || {
                    let digits =
                        (0..4).fold(0_i128, |all, _| all << 31 | i128::from(dice.below(1 << 31)));
                    digits & ((1 << bits) - 1)
                };
                let [a, b] = [number(), number()];
                let (count, of) = (a.min(b), a.max(b) + 1);
                let exact = ExactTime::new(count.into(), of.into()).to_f64().unwrap();
                assert_eq!(nearest(count, of), exact, "{count}/{of}");
            }
        }
    }
}
