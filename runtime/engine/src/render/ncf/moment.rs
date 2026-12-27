//! One scene file at one moment: what a value is now, and where a mistake stands.
use super::{
    Element, Kept, attach, elements, file::SceneFile, finite_scalar, fonts, patch::ArtworkPatch,
    place::transform, place_fits, rig,
};
use anyhow::{Context, Result, ensure};
use nothing_format::ncf::{self, ExactTime, Sample, UnqualifiedAttributes};
use nothing_picture::{Color, Place};
use std::{borrow::Cow, fmt, rc::Rc, sync::Arc};

pub(super) struct Moment<'a> {
    pub(super) rig: Option<&'a rig::Frame>,
    pub(super) inputs: &'a [String],
    pub(super) file: &'a Arc<SceneFile>,
    pub(super) fonts: &'a Arc<fonts::FontEnvironment>,
    pub(super) sample: Sample<'a>,
    pub(super) viewport: [f64; 2],
    pub(super) host: &'a attach::Host,
    pub(super) pose: Option<&'a ArtworkPatch>,
    /// Describing keeps work for the next frame. A single question about a
    /// scene keeps nothing.
    pub(super) kept: Option<&'a Kept>,
    pub(super) shaders: Shaders,
}

/// What becomes of the shaders that a scene links.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Shaders {
    Run,
    /// Whoever opened the project didn't say that they may.
    Refused,
    /// They count as if they weren't there. A question about a scene has no
    /// picture that one could change.
    LeftOut,
}

/// A drawable that has its turn now.
pub(super) struct Present {
    pub(super) place: Place,
    pub(super) opacity: f32,
    /// The moment a sequence shows, by its own clock.
    pub(super) source: Option<ExactTime>,
}

/// Stack entries for siblings share the enclosing clock and host.
#[derive(Clone, Default)]
pub(super) struct DrawableScope {
    pub(super) time: Option<Rc<ExactTime>>,
    pub(super) host: Option<Rc<attach::Host>>,
}

impl DrawableScope {
    pub(super) fn context<'a>(&'a self, root: &'a Moment<'_>) -> Moment<'a> {
        Moment {
            host: self.host.as_deref().unwrap_or(root.host),
            sample: Sample {
                time: self.time.as_deref().or(root.sample.time),
                ..root.sample
            },
            ..*root
        }
    }
}

impl<'a> Moment<'a> {
    /// The moment of a question about a scene: as it is written, without an
    /// edit, a changed input or its rig, and with nothing to keep.
    pub(super) fn asked(
        file: &'a Arc<SceneFile>,
        fonts: &'a Arc<fonts::FontEnvironment>,
        time: Option<&'a ExactTime>,
        viewport: [f64; 2],
        host: &'a attach::Host,
    ) -> Self {
        Self {
            rig: None,
            inputs: &[],
            file,
            fonts,
            sample: Sample {
                time,
                rate: file.rate.as_ref(),
                tracks: Some(&file.tracks),
            },
            viewport,
            host,
            pose: None,
            kept: None,
            shaders: Shaders::LeftOut,
        }
    }
}

impl Moment<'_> {
    /// How a drawable takes part now. It doesn't while its sequence isn't
    /// playing, or when a scale of zero hides it.
    pub(super) fn present(&self, node: Element<'_, '_>) -> Result<Option<Present>> {
        let source = if node.has_tag_name("sequence") {
            let Some(source) = self.placement_time(node)? else {
                return Ok(None);
            };
            Some(source)
        } else {
            None
        };
        let Some(place) = transform(self, node)? else {
            return Ok(None);
        };
        Ok(Some(Present {
            place,
            opacity: self.scalar(node, "opacity", 1.)?,
            source,
        }))
    }

    /// The same for all who leave out what is fully see-through.
    #[cfg(feature = "host-audio")]
    pub(super) fn visible(&self, node: Element<'_, '_>) -> Result<Option<Present>> {
        Ok(self.present(node)?.filter(|it| it.opacity != 0.))
    }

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
        if let Some(default) = default
            && !self.file.names.can_have(node, name)
        {
            return Ok(default);
        }
        self.sample.scalar(node, name, default)
    }

    pub(super) fn scalar(&self, node: Element<'_, '_>, name: &str, default: f64) -> Result<f32> {
        let value = self.number(node, name, Some(default))?;
        finite_scalar(value)
            .with_context(|| self.error(node, format!("{name} exceeds native coordinates")))
    }

    /// The children with one of the [`Names`](super::names::Names). They aren't
    /// searched for where there are none.
    #[inline(always)]
    pub(super) fn children<'a, 'input>(
        &self,
        node: Element<'a, 'input>,
        name: &'static str,
    ) -> impl Iterator<Item = Element<'a, 'input>> + use<'a, 'input> {
        let all = (self.file.names.can_have(node, name)).then(|| elements(node));
        (all.into_iter().flatten()).filter(move |child| child.has_tag_name(name))
    }

    /// The first of them.
    #[inline(always)]
    pub(super) fn child<'a, 'input>(
        &self,
        node: Element<'a, 'input>,
        name: &'static str,
    ) -> Option<Element<'a, 'input>> {
        self.children(node, name).next()
    }

    pub(super) fn copy(&self, node: Element<'_, '_>) -> Option<&str> {
        self.pose?.copy(self.file.doc.path(), node.range().start)
    }

    pub(super) fn required(&self, node: Element<'_, '_>, name: &str) -> Result<f32> {
        let value = self.number(node, name, None)?;
        finite_scalar(value)
            .with_context(|| self.error(node, format!("{name} exceeds native coordinates")))
    }

    pub(super) fn string<'n>(
        &self,
        node: Element<'n, '_>,
        name: &str,
        default: &'n str,
    ) -> Result<Cow<'n, str>> {
        if let Some(sample) = self.motion() {
            let value = sample.string(node, name, default);
            return (value.map(Cow::Owned)).map_err(|e| self.motion_error(node, e));
        }
        if self.file.tracks.animates(node, name) {
            return self.sample.string(node, name, default).map(Cow::Owned);
        }
        let written = (self.file.names.can_have(node, name))
            .then(|| node.unqualified_attribute(name))
            .flatten();
        Ok(Cow::Borrowed(written.unwrap_or(default)))
    }

    pub(super) fn color(&self, node: Element<'_, '_>, name: &str) -> Result<Color> {
        let [red, green, blue, alpha] = self.sample.colour(node, name)?.map(|part| part as f32);
        Ok(Color {
            red,
            green,
            blue,
            alpha,
        })
    }

    /// Map scene coordinates into its fixed viewport. Positive authored roll
    /// rotates the camera clockwise, so the world's view rotates the other way.
    pub(super) fn camera_view(&self, scene: Element<'_, '_>) -> Result<Place> {
        let Some(camera) = self
            .sample
            .camera(scene, self.viewport)
            .with_context(|| self.error(scene, "sample scene camera"))?
        else {
            return Ok(Place::HERE);
        };
        let turned = Place::turned(-camera.roll);
        let view = turned.after(&Place::scaled([camera.zoom; 2]));
        let [x, y] = view.at(camera.center);
        let [width, height] = self.viewport;
        let view = view.moved([width / 2. - x, height / 2. - y]);
        ensure!(
            place_fits(&view) && (camera.zoom as f32) > 0.,
            "{}",
            self.error(scene, "camera view exceeds native coordinates")
        );
        Ok(view)
    }

    fn placement_time(&self, node: Element<'_, '_>) -> Result<Option<ExactTime>> {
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

    pub(super) fn mapped<'a>(&'a self, time: &'a ExactTime) -> Moment<'a> {
        Moment {
            sample: Sample {
                time: Some(time),
                ..self.sample
            },
            ..*self
        }
    }

    pub(super) fn with_host<'a>(&'a self, host: &'a attach::Host) -> Moment<'a> {
        Moment { host, ..*self }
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
                &Kept::default(),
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
            use nothing_picture::Bounds;
            let time = ncf::frame_time(8, fps.0, fps.1);
            assert_eq!(
                scene.pick(viewport, &time, true, PickArea::Point([10.5, 3.5]), true)?,
                vec![vec![3]]
            );
            assert!(
                scene
                    .pick(viewport, &time, true, PickArea::Point([7.5, 4.5]), true)?
                    .is_empty()
            );
            assert_eq!(
                {
                    let pose = scene
                        .editor_pose(viewport, &time, &[3], true, None)?
                        .unwrap();
                    pose.sight.place().around(&pose.bounds)
                },
                Bounds {
                    min: [8., 2.],
                    max: [12., 6.]
                }
            );
        }
        Ok(())
    }

    #[cfg(feature = "host-audio")]
    #[test]
    fn what_takes_no_part_now_is_not_shown_hit_selected_or_measured() -> Result<()> {
        use crate::render::ncf::PickArea;
        let time = ncf::frame_time(0, 24, 1);
        for (open, close, takes_part) in [
            ("<group>", "</group>", true),
            ("<group opacity='0'>", "</group>", false),
            ("<group scale-y='0'>", "</group>", false),
            (
                "<sequence begin='1s' dur='1s' source-start='0s'>",
                "</sequence>",
                false,
            ),
        ] {
            let scene = source(&format!(
                r##"<scene width="8" height="8" frame-rate="24"><group>{open}<shape>
                  <rect width="8" height="8" anchor-u="0" anchor-v="0"/>
                  <fill><paint><solid color="#FF0000FF"/></paint></fill></shape>{close}</group></scene>"##
            ))?;
            let shows = pixel(&scene.paint_own_size(0)?, 4, 4) == RED;
            assert_eq!(shows, takes_part, "{open}");
            let point = PickArea::Point([4.; 2]);
            let hits = scene.pick([8, 8], &time, true, point, true)?;
            assert_eq!(!hits.is_empty(), takes_part, "{open}");
            // The group around it, and what stands in it.
            for path in [&[0][..], &[0, 0], &[0, 0, 0]] {
                let pose = scene.editor_pose([8, 8], &time, path, true, None)?;
                assert_eq!(pose.is_some(), takes_part, "{open} {path:?}");
            }
        }
        Ok(())
    }
}
