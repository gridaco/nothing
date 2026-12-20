use super::UnqualifiedAttributes;
use anyhow::{Context, Result, ensure};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive};
use roxmltree::Node;

/// Seconds as a rational. Authored frame addresses are converted only at
/// their owning scene's authored frame rate.
pub type ExactTime = BigRational;
pub type FrameRate = BigRational;

pub(super) fn integer(raw: &str) -> Result<BigInt> {
    let digits = raw.strip_prefix(['+', '-']).unwrap_or(raw);
    ensure!(
        !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()),
        "expected an integer, got {raw:?}"
    );
    Ok(raw.parse()?)
}

fn ratio(raw: &str) -> Result<BigRational> {
    if let Some((numerator, denominator)) = raw.split_once('/') {
        let denominator = integer(denominator)?;
        ensure!(denominator.is_positive(), "denominator must be positive");
        Ok(BigRational::new(integer(numerator)?, denominator))
    } else {
        Ok(BigRational::from_integer(integer(raw)?))
    }
}

pub fn seconds(raw: &str) -> Result<ExactTime> {
    let raw = raw
        .strip_suffix('s')
        .context("expected the seconds suffix s")?;
    let unsigned = raw.strip_prefix(['+', '-']).unwrap_or(raw);
    if let Some((whole, fraction)) = unsigned.split_once('.') {
        ensure!(
            !(whole.is_empty() && fraction.is_empty())
                && whole
                    .bytes()
                    .chain(fraction.bytes())
                    .all(|byte| byte.is_ascii_digit()),
            "invalid decimal time {raw:?}"
        );
        let power = u32::try_from(fraction.len())?;
        let numerator = integer(&format!(
            "{}{whole}{fraction}",
            if raw.starts_with('-') { "-" } else { "" }
        ))?;
        Ok(BigRational::new(numerator, BigInt::from(10).pow(power)))
    } else {
        ratio(raw)
    }
}

pub fn scene_rate(scene: Node) -> Result<Option<FrameRate>> {
    scene
        .unqualified_attribute("frame-rate")
        .map(|raw| {
            let rate = ratio(raw).context("invalid frame-rate")?;
            ensure!(rate.is_positive(), "frame-rate must be positive");
            Ok(rate)
        })
        .transpose()
}

pub fn rate_parts(rate: &FrameRate) -> Result<(u32, u32)> {
    Ok((
        rate.numer()
            .to_u32()
            .context("frame-rate numerator is out of range")?,
        rate.denom()
            .to_u32()
            .context("frame-rate denominator is out of range")?,
    ))
}

/// Convert a host sampling-grid address into exact seconds.
pub fn frame_time(frame: u32, numerator: u32, denominator: u32) -> ExactTime {
    let ticks = u64::from(frame) * u64::from(denominator);
    BigRational::new(ticks.into(), numerator.into())
}

/// Number of zero-based sampling-grid positions in [0, time).
pub fn frames_covering(time: &ExactTime, rate: &FrameRate) -> Result<u32> {
    ensure!(rate.is_positive(), "expected a positive frame-rate");
    if !time.is_positive() {
        return Ok(0);
    }
    (time * rate)
        .ceil()
        .to_integer()
        .to_u32()
        .context("duration is too long for the native frame grid")
}

pub(super) fn placement_time(raw: &str, rate: &FrameRate) -> Result<ExactTime> {
    match raw.strip_suffix('f') {
        Some(frames) => Ok(BigRational::from_integer(integer(frames)?) / rate),
        None => seconds(raw),
    }
}

pub(super) fn key_time(key: Node, rate: &FrameRate) -> Result<ExactTime> {
    match (
        key.unqualified_attribute("frame"),
        key.unqualified_attribute("time"),
    ) {
        (Some(frame), None) => Ok(BigRational::from_integer(integer(frame)?) / rate),
        (None, Some(time)) => seconds(time),
        _ => anyhow::bail!("a key needs exactly one frame or time address"),
    }
}

#[derive(Clone, Debug)]
pub struct Placement {
    pub begin: ExactTime,
    pub duration: ExactTime,
    pub source_start: ExactTime,
}

impl Placement {
    /// Sample from the source clock over a half-open parent interval.
    pub fn source_at(&self, parent_time: &ExactTime) -> Option<ExactTime> {
        let elapsed = parent_time - &self.begin;
        (!elapsed.is_negative() && elapsed < self.duration).then(|| &self.source_start + elapsed)
    }
}

pub fn placement(node: Node, rate: &FrameRate) -> Result<Placement> {
    ensure!(rate.is_positive(), "frame-rate must be positive");
    let required = |name: &str| {
        node.unqualified_attribute(name)
            .with_context(|| format!("missing {name}"))
    };
    let begin = placement_time(required("begin")?, rate).context("invalid begin")?;
    let duration = placement_time(required("dur")?, rate).context("invalid dur")?;
    ensure!(duration.is_positive(), "dur must be positive");
    let source_start = seconds(required("source-start")?).context("invalid source-start")?;
    Ok(Placement {
        begin,
        duration,
        source_start,
    })
}
