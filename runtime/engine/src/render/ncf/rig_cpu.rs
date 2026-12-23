//! Paint rigs on the processor, for builders without a GPU compositor.
use super::{Kept, Scene};
use crate::{FrameRate, graphics::SampleTime, render::skia};
use anyhow::{Context, Result, ensure};

impl Scene {
    /// Paint a standalone scene at its native size and the wrapper's frame rate.
    /// Returns premultiplied sRGB RGBA8 before project composition.
    pub fn paint_rig_cpu(&self, frame: u32, fps: FrameRate) -> Result<([u32; 2], Vec<u8>)> {
        ensure!(fps.0 > 0 && fps.1 > 0, "invalid frame rate");
        let viewport = self.file.viewport.context("expected a fixed canvas")?;
        let picture = self.describe(
            viewport.map(|v| v.ceil() as u32).into(),
            false,
            (SampleTime::at(frame, None, 0), fps),
            &Kept::default(),
            0..usize::MAX,
            None,
        )?;
        let raster = skia::raster(&picture, &skia::Kept::default())?;
        Ok((raster.size, raster.rgba))
    }
}
