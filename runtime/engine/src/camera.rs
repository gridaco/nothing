//! The cameras of a shot, of which one shows each of its frames.
use crate::{
    Shot,
    graphics::{AnimatedScalar, SampleTime},
    render::affine::SampledTransform,
};
use anyhow::{Context, Result, ensure};

#[derive(Clone, Debug, PartialEq)]
pub enum Camera {
    /// Looks straight at the picture. What isn't given is as if there were no
    /// camera.
    Orthographic {
        id: String,
        center_x: Option<AnimatedScalar>,
        center_y: Option<AnimatedScalar>,
        zoom: Option<AnimatedScalar>,
        roll: Option<AnimatedScalar>,
    },
    Perspective {
        id: String,
        position: [AnimatedScalar; 3],
        rotation: [AnimatedScalar; 3],
        fov_y: AnimatedScalar,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct CameraCut {
    pub start: u32,
    pub end: u32,
    pub camera: String,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PerspectiveView {
    pub position: [f32; 3],
    pub rotation_degrees: [f32; 3],
    pub fov_y_degrees: f32,
}

impl Camera {
    pub fn id(&self) -> &str {
        match self {
            Self::Orthographic { id, .. } | Self::Perspective { id, .. } => id,
        }
    }

    fn validate(&self) -> Result<()> {
        let id = self.id();
        ensure!(
            !id.is_empty()
                && id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_'),
            "invalid camera ID {id:?}"
        );
        match self {
            Self::Orthographic {
                center_x,
                center_y,
                zoom,
                roll,
                ..
            } => {
                for (name, track) in [
                    ("center-x", center_x),
                    ("center-y", center_y),
                    ("roll", roll),
                ] {
                    if let Some(track) = track {
                        track.range(name)?;
                    }
                }
                if let Some(zoom) = zoom {
                    ensure!(zoom.range("zoom")?[0] > 0., "camera zoom must be positive");
                }
            }
            Self::Perspective {
                position,
                rotation,
                fov_y,
                ..
            } => {
                for axis in position.iter().chain(rotation) {
                    axis.range("camera pose")?;
                }
                let [lo, hi] = fov_y.range("fov-y")?;
                ensure!(
                    lo > 0. && hi < 180.,
                    "camera fov-y must lie between 0 and 180 degrees"
                );
            }
        }
        Ok(())
    }

    pub(crate) fn affine(&self, time: SampleTime, size: [u32; 2]) -> Option<SampledTransform> {
        let Self::Orthographic {
            center_x,
            center_y,
            zoom,
            roll,
            ..
        } = self
        else {
            return None;
        };
        let value = |track: &Option<AnimatedScalar>, default| {
            track.as_ref().map_or(default, |track| track.at(time))
        };
        let [half_x, half_y] = size.map(|side| side as f32 * 0.5);
        let [x, y] = [value(center_x, half_x), value(center_y, half_y)];
        SampledTransform::around(
            [x, y].map(f64::from),
            f64::from(-value(roll, 0.)),
            f64::from(value(zoom, 1.)),
            [half_x - x, half_y - y].map(f64::from),
        )
    }

    pub(crate) fn perspective(&self, time: SampleTime) -> Option<PerspectiveView> {
        let Self::Perspective {
            position,
            rotation,
            fov_y,
            ..
        } = self
        else {
            return None;
        };
        Some(PerspectiveView {
            position: std::array::from_fn(|i| position[i].at(time)),
            rotation_degrees: std::array::from_fn(|i| rotation[i].at(time)),
            fov_y_degrees: fov_y.at(time),
        })
    }
}

impl Shot {
    pub(crate) fn validate_cameras(&self) -> Result<()> {
        let mut ids = std::collections::HashSet::new();
        for camera in &self.cameras {
            camera
                .validate()
                .with_context(|| format!("camera {:?}", camera.id()))?;
            ensure!(
                ids.insert(camera.id()),
                "duplicate camera ID {:?}",
                camera.id()
            );
        }
        if let Some(id) = &self.camera {
            ensure!(ids.contains(id.as_str()), "unknown default camera {id:?}");
        }
        let mut next = 0;
        for cut in &self.camera_cuts {
            ensure!(
                cut.start == next && cut.end > next && cut.end <= self.duration,
                "camera cuts must cover the placement exactly once in order"
            );
            ensure!(
                ids.contains(cut.camera.as_str()),
                "unknown camera {:?}",
                cut.camera
            );
            next = cut.end;
        }
        ensure!(
            self.camera_cuts.is_empty() || next == self.duration,
            "camera cuts do not cover the whole placement"
        );
        if self.scene_3d().is_some() {
            let perspective = |id: &str| {
                self.cameras
                    .iter()
                    .any(|c| matches!(c, Camera::Perspective { .. }) && c.id() == id)
            };
            let valid = if self.camera_cuts.is_empty() {
                self.camera.as_deref().is_some_and(perspective)
            } else {
                self.camera_cuts.iter().all(|cut| perspective(&cut.camera))
            };
            ensure!(
                valid,
                "scene3d requires a selected perspective camera for the entire picture placement"
            );
        }
        Ok(())
    }

    pub fn camera_at(&self, frame: u32) -> Option<&Camera> {
        let id = if self.camera_cuts.is_empty() {
            self.camera.as_deref()?
        } else {
            // Cuts are written in placement frames. The shot's clock starts at its in-point.
            let frame = frame.saturating_sub(self.inpoint);
            let index = self.camera_cuts.partition_point(|cut| cut.end <= frame);
            self.camera_cuts.get(index)?.camera.as_str()
        };
        self.cameras.iter().find(|camera| camera.id() == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::{Exposure, ScalarKey};

    fn still(value: f32) -> AnimatedScalar {
        AnimatedScalar::Value(value.try_into().unwrap())
    }

    #[test]
    fn camera_roll_rotates_the_world_about_the_authored_center_and_pan_is_inverse() {
        for (center_x, roll, expected) in [
            (1000., 0., [980., 560.]),
            (1010., 0., [960., 560.]),
            (1000., 90., [980., 520.]),
        ] {
            let view = Camera::Orthographic {
                id: "view".into(),
                center_x: Some(still(center_x)),
                center_y: Some(still(540.)),
                zoom: Some(still(2.)),
                roll: Some(still(roll)),
            };
            let time = SampleTime::at(0, None, 0);
            let transform = view.affine(time, [1920, 1080]).unwrap();
            assert_eq!(transform.map_point([1010., 550.]), expected);
        }
    }

    #[test]
    fn switching_angles_preserves_detail_time_and_samples_the_pose_within_the_shutter() -> Result<()>
    {
        let key = |frame, value: f32| ScalarKey {
            frame,
            value: value.try_into().unwrap(),
            ease: Default::default(),
        };
        let cut = |camera: &str, start, end| CameraCut {
            start,
            end,
            camera: camera.into(),
        };
        let shot = Shot {
            cameras: vec![
                Camera::Orthographic {
                    id: "wide".into(),
                    center_x: None,
                    center_y: None,
                    zoom: None,
                    roll: None,
                },
                Camera::Perspective {
                    id: "close".into(),
                    position: [still(0.), still(0.), still(22.)],
                    rotation: Default::default(),
                    fov_y: AnimatedScalar::Keys(vec![key(0, 20.), key(10, 30.)]),
                },
            ],
            camera_cuts: vec![cut("wide", 0, 6), cut("close", 6, 10)],
            ..Shot::black(10)
        };
        shot.validate_cameras()?;
        let selected = shot.camera_at(6).unwrap();
        let shutter = Some(Exposure {
            samples: 2,
            angle_degrees: 360,
        });
        for (sample, expected) in [(0, 26.25), (1, 26.75)] {
            let view = selected
                .perspective(SampleTime::at(6, shutter, sample))
                .unwrap();
            assert_eq!(view.fov_y_degrees, expected);
        }
        Ok(())
    }
}
