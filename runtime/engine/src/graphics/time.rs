//! The moments that a frame of the film shows.
use crate::project::FrameRate;
use anyhow::{Result, ensure};
use nothing_format::ncf::{ExactTime, frame_time};

/// How long the shutter is open, from the moment of the frame on. Scenes are
/// painted at each of the samples. A movie stands still meanwhile.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Exposure {
    pub samples: u8,
    pub angle_degrees: u16,
}

impl Exposure {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (2..=8).contains(&self.samples) && (1..=360).contains(&self.angle_degrees),
            "exposure requires 2–8 samples and 1–360 degrees"
        );
        Ok(())
    }
}

/// A frame and an exact part of the next one.
#[derive(Copy, Clone, PartialEq, Eq)]
pub(crate) struct SampleTime {
    pub(crate) frame: u32,
    numerator: u32,
    denominator: u32,
}

impl SampleTime {
    /// One of the samples of a frame. Each stands for the middle of its share
    /// of the time that the shutter is open.
    pub(crate) fn at(frame: u32, exposure: Option<Exposure>, sample: u32) -> Self {
        let (numerator, denominator) = exposure.map_or((0, 1), |e| {
            (
                (2 * sample + 1) * u32::from(e.angle_degrees),
                2 * u32::from(e.samples) * 360,
            )
        });
        Self {
            frame,
            numerator,
            denominator,
        }
    }

    pub(crate) fn with_fraction(mut self, fraction: Option<(u32, u32)>) -> Self {
        if let Some((numerator, denominator)) = fraction {
            self.numerator = numerator;
            self.denominator = denominator;
        }
        self
    }

    pub(crate) fn fraction(self) -> f64 {
        f64::from(self.numerator) / f64::from(self.denominator)
    }

    pub(crate) fn exact_seconds(self, fps: FrameRate) -> ExactTime {
        let whole = frame_time(self.frame, fps.0, fps.1);
        let part = frame_time(self.numerator, fps.0, fps.1);
        whole + part / ExactTime::from_integer(self.denominator.into())
    }
}
