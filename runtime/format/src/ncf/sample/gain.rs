//! Prepared sequence gain on the output sample grid. Never parse XML in the mixer.
use super::{
    ExactTime, FrameRate, Key, Position, Track, UnqualifiedAttributes, finite, linear, located,
};
use anyhow::{Result, ensure};
use num_traits::{Signed, ToPrimitive};
use roxmltree::Node;
use std::borrow::Cow;

/// The gain on one use of a sequence, including the base after a track releases.
#[derive(Debug, PartialEq)]
pub struct SequenceGain {
    base: f64,
    tracks: Vec<GainTrack>,
}

#[derive(Debug, PartialEq)]
enum GainTrack {
    Grid(Track<f64, i128>),
    Exact(Track<f64>),
}

impl SequenceGain {
    /// Prepare the ordinary gain tracks of a validated sequence. At output
    /// time t, the placement's parent reads t + parent_offset. Shift all
    /// authored instants once, before looking up any samples.
    pub fn prepare(
        owner: Node,
        rate: &FrameRate,
        parent_offset: &ExactTime,
        sample_rate: u32,
    ) -> Result<Self> {
        ensure!(
            owner.has_tag_name("sequence"),
            "expected a sequence placement"
        );
        ensure!(rate.is_positive(), "expected a positive scene frame rate");
        ensure!(sample_rate > 0, "expected a positive sample rate");
        ensure!(
            !owner
                .children()
                .any(|n| n.has_tag_name("morph-target") && n.has_unqualified_attribute("gain")),
            "rig-driven gain needs the rig evaluator"
        );
        let scale = ExactTime::from_integer(sample_rate.into());
        let at = |time: ExactTime| (time - parent_offset) * &scale;
        let gain = |raw: &str| {
            let n = finite(raw)?;
            ensure!(n >= 0., "invalid gain value {n}");
            Ok(n)
        };
        let base = gain(owner.unqualified_attribute("gain").unwrap_or("1"))?;
        let mut tracks = Vec::new();
        for node in owner.children().filter(|n| {
            n.has_tag_name("animate") && n.unqualified_attribute("attributeName") == Some("gain")
        }) {
            let (track, action) = located(node, || Track::from_node(node, rate))?;
            ensure!(action.is_none(), "an action cannot animate gain");
            let keys = track
                .keys
                .into_iter()
                .map(|k| {
                    let value = located(k.value, || {
                        gain(k.value.unqualified_attribute("value").unwrap())
                    })?;
                    Ok(Key {
                        time: at(k.time),
                        value,
                        easing: k.easing,
                    })
                })
                .collect::<Result<_>>()?;
            tracks.push(Track {
                keys,
                end: at(track.end),
                freeze: track.freeze,
            });
        }
        // Ordinary tracks replace, never crossfade. Reverse stable activation
        // order makes the latest eligible track win, with the last tie first.
        tracks.sort_by(|a, b| a.keys[0].time.cmp(&b.keys[0].time));
        let tracks = tracks.into_iter().rev().map(GainTrack::prepare).collect();
        Ok(Self { base, tracks })
    }

    pub fn at_sample(&self, sample: u64) -> f64 {
        self.tracks
            .iter()
            .find_map(|track| match track {
                GainTrack::Grid(t) => t.gain(i128::from(sample)),
                GainTrack::Exact(t) => t.gain(Cow::Owned(ExactTime::from_integer(sample.into()))),
            })
            .unwrap_or(self.base)
    }
}

impl<Time> Track<f64, Time> {
    fn gain(&self, position: impl Position<Time>) -> Option<f64> {
        let (i, progress) = self.select(position)?;
        let left = self.keys[i].value;
        Some(match progress {
            None => left,
            Some(u) => linear(left, self.keys[i + 1].value, u),
        })
    }
}

impl GainTrack {
    fn prepare(track: Track<f64>) -> Self {
        // No rounding, including for repeats shorter than a single sample.
        // Restrict the integer path to times with exactly representable differences.
        fn index(t: &ExactTime) -> Option<i128> {
            let n = t.numer().to_i64()?;
            (t.is_integer() && n.unsigned_abs() <= 1 << 52).then_some(i128::from(n))
        }
        let Some(end) = index(&track.end) else {
            return Self::Exact(track);
        };
        let keys = track
            .keys
            .iter()
            .map(|k| {
                Some(Key {
                    time: index(&k.time)?,
                    easing: k.easing,
                    value: k.value,
                })
            })
            .collect::<Option<_>>();
        match keys {
            Some(keys) => Self::Grid(Track {
                keys,
                end,
                freeze: track.freeze,
            }),
            None => Self::Exact(track),
        }
    }
}

impl Position<i128> for i128 {
    fn is_before(&self, time: &Self) -> bool {
        self < time
    }

    fn is_at(&self, time: &Self) -> bool {
        self == time
    }

    fn repeated(self, start: &Self, last: &Self) -> Self {
        start + (self - start) % (last - start)
    }

    fn fraction(&self, left: &Self, right: &Self) -> f64 {
        (self - left) as f64 / (right - left) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ncf::{Sample, seconds};

    #[test]
    fn sampled_gain_agrees_with_exact_track_selection_across_overlays_and_repeats() -> Result<()> {
        // Deliberately put the latest activation first. Both early layers
        // begin together. The last declaration wins their tie until release.
        let xml = roxmltree::Document::parse(
            r#"
            <sequence gain="0.125">
              <animate attributeName="gain">
                <key frame="2" value="3" ease="hold"/>
                <key frame="3" value="2"/>
              </animate>
              <animate attributeName="gain" fill="freeze" repeatCount="2">
                <key time="1/48000s" value="0" ease="spline" keySplines="0.2 0.1 0.8 1"/>
                <key time="9/48000s" value="1"/>
              </animate>
              <animate attributeName="gain">
                <key time="1/48000s" value="0.75" ease="linear"/>
                <key frame="4" value="1.25"/>
              </animate>
            </sequence>"#,
        )?;
        let owner = xml.root_element();
        let rate = FrameRate::from_integer(24000.into());
        for shift in ["0s", "-2/48000s", "1/96000s"] {
            let offset = seconds(shift)?;
            let gain = SequenceGain::prepare(owner, &rate, &offset, 48000)?;
            for index in (0..24).chain((0..24).rev()) {
                let time = ExactTime::new(index.into(), 48000.into()) + &offset;
                let sample = Sample {
                    time: Some(&time),
                    rate: Some(&rate),
                    tracks: None,
                };
                let expected = sample.scalar(owner, "gain", Some(1.))?;
                assert_eq!(gain.at_sample(index), expected, "{shift} at {index}");
            }
        }
        Ok(())
    }

    #[test]
    fn a_gain_key_one_sub_float_instant_after_the_sample_stays_later() -> Result<()> {
        let xml = roxmltree::Document::parse(
            r#"
            <sequence>
              <animate attributeName="gain" fill="freeze">
                <key frame="12" value="0" ease="linear"/>
                <key time="0.500000000000000000000000000001s" value="0.5"/>
              </animate>
            </sequence>"#,
        )?;
        let gain = SequenceGain::prepare(
            xml.root_element(),
            &FrameRate::from_integer(24.into()),
            &ExactTime::default(),
            48000,
        )?;
        assert_eq!(gain.at_sample(23999), 1.);
        assert_eq!(gain.at_sample(24000), 0.);
        assert_eq!(gain.at_sample(24001), 0.5);
        Ok(())
    }
}
