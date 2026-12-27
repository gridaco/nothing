//! Numbers with keys on the clock of what they belong to.
use crate::{graphics::SampleTime, model::Easing};
use anyhow::{Context, Result, ensure};
use serde::Serialize;

/// A finite number. Zero has no sign, so two that are equal are written alike.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(into = "f32")]
pub struct Scalar(f32);

impl TryFrom<f32> for Scalar {
    type Error = anyhow::Error;

    fn try_from(value: f32) -> Result<Self> {
        ensure!(value.is_finite(), "expected a finite channel value");
        Ok(Self(if value == 0. { 0. } else { value }))
    }
}

impl From<Scalar> for f32 {
    fn from(value: Scalar) -> Self {
        value.0
    }
}

/// How a number gets from one key to the next.
#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Timing {
    #[default]
    Linear,
    Hold,
    Cubic([Scalar; 4]),
}

impl Timing {
    fn is_linear(&self) -> bool {
        matches!(self, Self::Linear)
    }

    /// The curve is the model's, so a value an editor shows is the one drawn.
    fn progress(self, elapsed: f64) -> f64 {
        match self {
            Self::Linear => Easing::Linear,
            Self::Hold => Easing::Hold,
            Self::Cubic(points) => Easing::Cubic(points.map(|n| f64::from(n.0))),
        }
        .progress(elapsed)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ScalarKey {
    pub frame: u32,
    pub value: Scalar,
    #[serde(skip_serializing_if = "Timing::is_linear")]
    pub ease: Timing,
}

/// The value at a frame and a part of the next one.
pub(crate) fn sample_keys(keys: &[ScalarKey], frame: u32, fraction: f64) -> f32 {
    let next = keys.partition_point(|key| key.frame <= frame);
    if next == 0 {
        return keys[0].value.0;
    }
    let from = keys[next - 1];
    let Some(to) = keys.get(next) else {
        return from.value.0;
    };
    if from.frame == frame && fraction == 0. {
        return from.value.0;
    }
    let elapsed = (f64::from(frame - from.frame) + fraction) / f64::from(to.frame - from.frame);
    let t = from.ease.progress(elapsed);
    let value = f64::from(from.value.0) * (1. - t) + f64::from(to.value.0) * t;
    // Without a sign for zero, as in a key.
    value as f32 + 0.
}

fn validate_keys(name: &str, keys: &[ScalarKey]) -> Result<()> {
    keys.first()
        .with_context(|| format!("{name} channel requires at least one key"))?;
    ensure!(
        keys.windows(2).all(|pair| pair[0].frame < pair[1].frame),
        "{name} channel frames must strictly increase"
    );
    for key in keys {
        if let Timing::Cubic(controls) = key.ease {
            ensure!(
                controls.iter().all(|p| (0.0..=1.0).contains(&p.0)),
                "{name} cubic controls must be between 0 and 1"
            );
        }
    }
    Ok(())
}

/// A number that stays, or one with keys.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum AnimatedScalar {
    Value(Scalar),
    Keys(Vec<ScalarKey>),
}

impl Default for AnimatedScalar {
    fn default() -> Self {
        Self::Value(Scalar::default())
    }
}

impl AnimatedScalar {
    pub(crate) fn at(&self, time: SampleTime) -> f32 {
        match self {
            Self::Value(value) => value.0,
            Self::Keys(keys) => sample_keys(keys, time.frame, time.fraction()),
        }
    }

    /// The lowest and the highest of its values, if the keys are in order.
    pub(crate) fn range(&self, name: &str) -> Result<[f32; 2]> {
        match self {
            Self::Value(value) => Ok([value.0; 2]),
            Self::Keys(keys) => {
                validate_keys(name, keys)?;
                let values = keys.iter().map(|key| key.value.0);
                Ok(
                    values.fold([f32::INFINITY, f32::NEG_INFINITY], |[lo, hi], value| {
                        [lo.min(value), hi.max(value)]
                    }),
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(frame: u32, value: f32, ease: Timing) -> ScalarKey {
        let value = value.try_into().expect("a finite value");
        ScalarKey { frame, value, ease }
    }

    fn curve(points: [f32; 4]) -> Timing {
        Timing::Cubic(points.map(|point| point.try_into().expect("a finite point")))
    }

    #[test]
    fn a_value_goes_on_as_the_key_before_it_says() -> Result<()> {
        let track = AnimatedScalar::Keys(vec![
            key(4, 10., Timing::Hold),
            key(8, 20., Timing::Linear),
            key(16, 40., curve([0.5, 0., 0.5, 1.])),
            key(24, 0., Timing::Linear),
        ]);
        let at = |frame, part| {
            let time = SampleTime::at(frame, None, 0).with_fraction(Some((part, 4)));
            track.at(time)
        };
        // The first and the last value stay outside of the keys.
        assert_eq!(
            [at(0, 0), at(4, 0), at(24, 0), at(90, 1)],
            [10., 10., 0., 0.]
        );
        // Held to the end of its last frame.
        assert_eq!([at(7, 3), at(8, 0)], [10., 20.]);
        assert_eq!([at(12, 0), at(12, 2)], [30., 31.25]);
        // The curve starts slowly, and has its middle in the middle.
        assert_eq!(at(20, 0), 20.);
        assert!((35. ..37.).contains(&at(18, 0)), "{}", at(18, 0));
        assert_eq!(track.range("a value")?, [0., 40.]);
        Ok(())
    }

    #[test]
    fn keys_that_make_no_sense_are_refused() {
        let once = |ease| vec![key(4, 1., ease)];
        for (keys, reason) in [
            (vec![], "at least one key"),
            (
                [once(Timing::Hold), once(Timing::Hold)].concat(),
                "must strictly increase",
            ),
            (once(curve([0.5, 0., 1.5, 1.])), "between 0 and 1"),
        ] {
            let refused = AnimatedScalar::Keys(keys).range("a value").unwrap_err();
            assert!(refused.to_string().contains(reason), "{refused}");
        }
    }
}
