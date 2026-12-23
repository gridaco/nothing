//! One scene file at one moment: what a value is now, and where a mistake stands.
use super::{
    BrushBatch, Element, attach, file::SceneFile, finite_scalar, fonts, patch::ArtworkPatch, rig,
};
use crate::media::VideoReader;
use anyhow::{Context, Result, ensure};
use nothing_format::ncf::{self, ExactTime, Sample};
use skia_safe::{Color4f, Matrix};
use std::{cell::RefCell, fmt, rc::Rc};

#[derive(Clone, Copy, Default)]
pub(super) struct LayerState {
    /// A zero-opacity ancestor discards the picture, but sampled errors
    /// in a rig still belong to the requested frame.
    pub(super) discarded: bool,
    /// Source filters can change the device grid and layer precision.
    pub(super) filtered: bool,
}

pub(super) struct PictureContext<'a> {
    pub(super) brushes: Option<&'a BrushBatch<'a>>,
    pub(super) layers: LayerState,
    pub(super) rig: Option<&'a rig::Frame>,
    pub(super) inputs: &'a [String],
    pub(super) file: &'a SceneFile,
    pub(super) fonts: &'a fonts::FontEnvironment,
    pub(super) sample: Sample<'a>,
    pub(super) viewport: [f64; 2],
    pub(super) host: &'a attach::Host,
    pub(super) reader: Option<&'a RefCell<VideoReader>>,
    pub(super) pose: Option<&'a ArtworkPatch>,
}

/// Stack entries for siblings share the enclosing clock, host and layers.
#[derive(Clone, Default)]
pub(super) struct DrawableScope {
    pub(super) layers: LayerState,
    pub(super) time: Option<Rc<ExactTime>>,
    pub(super) host: Option<Rc<attach::Host>>,
}

impl DrawableScope {
    pub(super) fn context<'a>(&'a self, root: &'a PictureContext<'_>) -> PictureContext<'a> {
        PictureContext {
            layers: LayerState {
                discarded: root.layers.discarded || self.layers.discarded,
                filtered: root.layers.filtered || self.layers.filtered,
            },
            host: self.host.as_deref().unwrap_or(root.host),
            sample: Sample {
                time: self.time.as_deref().or(root.sample.time),
                rate: root.sample.rate,
            },
            ..*root
        }
    }
}

impl PictureContext<'_> {
    pub(super) fn error(
        &self,
        node: Element<'_, '_>,
        diagnostic: impl fmt::Display,
    ) -> anyhow::Error {
        anyhow::anyhow!(
            "{}: {diagnostic}",
            ncf::location(self.file.doc.path(), node)
        )
    }

    pub(super) fn points(&self, node: Element<'_, '_>) -> Result<Vec<[f64; 2]>> {
        if let Some(sample) = self.motion() {
            return Ok(sample
                .points(node)
                .map_err(|e| self.motion_error(node, e))?
                .into_iter()
                .map(|(x, y)| [x, y])
                .collect());
        }
        self.sample.points(node)
    }

    pub(super) fn path_data(&self, node: Element<'_, '_>) -> Result<String> {
        if let Some(sample) = self.motion() {
            return sample
                .path_data(node)
                .map_err(|e| self.motion_error(node, e));
        }
        self.sample.path_data(node)
    }

    pub(super) fn number(
        &self,
        node: Element<'_, '_>,
        name: &str,
        default: Option<f64>,
    ) -> Result<f64> {
        if let Some(sample) = self.motion() {
            return sample
                .scalar(node, name, default)
                .map_err(|e| self.motion_error(node, e));
        }
        self.sample.scalar(node, name, default)
    }

    pub(super) fn scalar(&self, node: Element<'_, '_>, name: &str, default: f64) -> Result<f32> {
        let value = self.number(node, name, Some(default))?;
        finite_scalar(value)
            .with_context(|| self.error(node, format!("{name} exceeds native coordinates")))
    }

    pub(super) fn copy(&self, node: Element<'_, '_>) -> Option<&str> {
        self.pose?.copy(self.file.doc.path(), node.range().start)
    }

    pub(super) fn required(&self, node: Element<'_, '_>, name: &str) -> Result<f32> {
        let value = self.number(node, name, None)?;
        finite_scalar(value)
            .with_context(|| self.error(node, format!("{name} exceeds native coordinates")))
    }

    pub(super) fn string(
        &self,
        node: Element<'_, '_>,
        name: &str,
        default: &str,
    ) -> Result<String> {
        if let Some(sample) = self.motion() {
            return sample
                .string(node, name, default)
                .map_err(|e| self.motion_error(node, e));
        }
        self.sample.string(node, name, default)
    }

    pub(super) fn color(&self, node: Element<'_, '_>, name: &str) -> Result<Color4f> {
        let [r, g, b, a] = self.sample.colour(node, name)?;
        Ok(Color4f::new(r as f32, g as f32, b as f32, a as f32))
    }

    /// Map scene coordinates into its fixed viewport. Positive authored roll
    /// rotates the camera clockwise, so the world's view rotates the other way.
    pub(super) fn camera_view(&self, scene: Element<'_, '_>) -> Result<Matrix> {
        let Some(camera) = self
            .sample
            .camera(scene, self.viewport)
            .with_context(|| self.error(scene, "sample scene camera"))?
        else {
            return Ok(Matrix::new_identity());
        };
        let [cx, cy] = camera.center;
        let [half_width, half_height] = self.viewport.map(|n| n * 0.5);
        let (sin, cos) = (-camera.roll).to_radians().sin_cos();
        let (a, b, d, e) = (
            cos * camera.zoom,
            -sin * camera.zoom,
            sin * camera.zoom,
            cos * camera.zoom,
        );
        let view = Matrix::new_all(
            a as f32,
            b as f32,
            (half_width - a * cx - b * cy) as f32,
            d as f32,
            e as f32,
            (half_height - d * cx - e * cy) as f32,
            0.,
            0.,
            1.,
        );
        ensure!(
            view.is_finite() && (camera.zoom as f32) > 0.,
            "{}",
            self.error(scene, "camera view exceeds native coordinates")
        );
        Ok(view)
    }

    pub(super) fn placement_time(&self, node: Element<'_, '_>) -> Result<Option<ExactTime>> {
        let time = self
            .sample
            .time
            .context("a sequence requires a sample time")?;
        let placement = self
            .file
            .placements
            .get(&node.range().start)
            .with_context(|| self.error(node, "sequence is missing from its prepared document"))?;
        Ok(placement.source_at(time))
    }

    #[cfg(feature = "host-audio")]
    pub(super) fn mapped<'a>(&'a self, time: &'a ExactTime) -> PictureContext<'a> {
        PictureContext {
            brushes: self.brushes,
            layers: self.layers,
            sample: Sample {
                time: Some(time),
                rate: self.sample.rate,
            },
            file: self.file,
            fonts: self.fonts,
            viewport: self.viewport,
            host: self.host,
            reader: self.reader,
            rig: self.rig,
            inputs: self.inputs,
            pose: self.pose,
        }
    }

    pub(super) fn with_host<'a>(&'a self, host: &'a attach::Host) -> PictureContext<'a> {
        PictureContext { host, ..*self }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
    use crate::{graphics::SampleTime, project::FrameRate};

    #[test]
    fn camera_cuts_and_pose_share_the_viewport_in_picture_pick_and_bounds() -> Result<()> {
        let scene = source(
            r##"<scene width="20" height="16" frame-rate="24" camera="wide" background="#0000FFFF">
          <camera id="wide"/>
          <camera id="close" center-x="5" center-y="4" zoom="2" roll="90">
            <animate attributeName="center-x" fill="freeze">
              <key frame="8" value="5" ease="linear"/><key frame="12" value="6"/>
            </animate>
          </camera>
          <animate attributeName="camera" fill="freeze">
            <key frame="0" value="wide" ease="hold"/><key frame="8" value="close"/>
          </animate>
          <shape><rect anchor-u="0" anchor-v="0" offset-x="6" offset-y="3" width="2" height="2"/>
            <fill><paint><solid color="#FF0000FF"/></paint></fill>
          </shape>
        </scene>"##,
        )?;
        let viewport = [20, 16];
        let fps = FrameRate(24, 1);
        let draw = |frame| {
            scene.paint_frame(
                viewport,
                SampleTime::at(frame, None, 0),
                fps,
                true,
                &RefCell::default(),
                None,
            )
        };
        let blue = [0, 0, 255, 255];
        let red = [255, 0, 0, 255];
        let wide = draw(7)?;
        let close = draw(8)?;
        let animated = draw(10)?;
        assert_eq!(pixel(&wide, 7, 4), red);
        assert_eq!(pixel(&close, 7, 4), blue);
        assert_eq!(pixel(&close, 10, 3), red);
        assert_eq!(pixel(&close, 10, 6), blue);
        assert_eq!(pixel(&animated, 10, 6), red);
        for raster in [wide, close, animated] {
            assert_eq!(pixel(&raster, 0, 0), blue);
        }
        #[cfg(feature = "host-audio")]
        {
            use crate::render::ncf::PickArea;
            use skia_safe::{Point, Rect};
            let time = ncf::frame_time(8, fps.0, fps.1);
            assert_eq!(
                scene.pick(
                    viewport,
                    &time,
                    true,
                    PickArea::Point(Point::new(10.5, 3.5)),
                    true
                )?,
                vec![vec![3]]
            );
            assert!(
                scene
                    .pick(
                        viewport,
                        &time,
                        true,
                        PickArea::Point(Point::new(7.5, 4.5)),
                        true
                    )?
                    .is_empty()
            );
            assert_eq!(
                {
                    let pose = scene
                        .editor_pose(viewport, &time, &[3], true, None)?
                        .unwrap();
                    pose.matrix.map_rect(pose.bounds).0
                },
                Rect::new(8., 2., 12., 6.)
            );
        }
        Ok(())
    }
}
