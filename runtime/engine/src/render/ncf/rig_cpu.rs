//! Exercise the native artwork painter on builders without a GPU compositor.
use super::Scene;
use crate::{FrameRate, graphics::SampleTime, media::VideoReader};
use anyhow::{Context, Result, ensure};
use std::cell::RefCell;

impl Scene {
    /// Paint a standalone scene at its native size and the wrapper's frame rate.
    /// Returns premultiplied sRGB RGBA8 before project composition.
    pub fn paint_rig_cpu(&self, frame: u32, fps: FrameRate) -> Result<([u32; 2], Vec<u8>)> {
        ensure!(fps.0 > 0 && fps.1 > 0, "invalid frame rate");
        let viewport = self.file.viewport.context("expected a fixed canvas")?;
        let raster = self.paint_frame(
            viewport.map(|v| v.ceil() as u32),
            SampleTime::at(frame, None, 0),
            fps,
            false,
            &RefCell::new(VideoReader::default()),
            None,
        )?;
        Ok((raster.size, raster.rgba))
    }
}
