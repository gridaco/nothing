//! What a frame of the film shows, as numbers and names. No parser, decoder or GPU types.
use crate::project::{GraphicsPlacement, Project, Shot};
use anyhow::{Result, bail};
use serde::Serialize;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FrameRequest {
    pub timeline_frame: u32,
    /// Frame in this shot, starting at zero independently of any media trim.
    pub shot_frame: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub camera: Option<String>,
    pub camera_selection: CameraSelection,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<PathBuf>,
    /// Resolved to the decoded presentation ordinal in a rendered video's trace.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_frame: Option<u32>,
    /// The scenes above the shot in paint order, each on its own clock.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub overlays: Vec<OverlayFrameRequest>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CameraSelection {
    Identity,
    DetailDefault,
    PlacementCut,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OverlayFrameRequest {
    pub detail: String,
    pub local_frame: u32,
}

impl Project {
    /// The overlays that a film frame shows, in paint order: where each stands
    /// in the list, and the frame of its scene's own clock.
    pub(crate) fn active_overlays(
        &self,
        frame: u32,
    ) -> impl Iterator<Item = (usize, &GraphicsPlacement, u32)> {
        self.overlays
            .iter()
            .enumerate()
            .filter(|(_, overlay)| overlay.enabled)
            .filter_map(move |(index, overlay)| Some((index, overlay, overlay.local_frame(frame)?)))
    }

    /// The shot at a film frame and its own clock there. The clock reads the
    /// shot's in-point at its first frame, regardless of source trim.
    pub(crate) fn shot_at(&self, frame: u32) -> Result<(&Shot, u32)> {
        let mut local = frame;
        for shot in &self.shots {
            if local < shot.duration {
                return Ok((shot, local + shot.inpoint));
            }
            local -= shot.duration;
        }
        bail!("frame {frame} is outside the project")
    }

    pub(crate) fn request(&self, frame: u32) -> Result<FrameRequest> {
        let (shot, shot_frame) = self.shot_at(frame)?;
        Ok(FrameRequest {
            timeline_frame: frame,
            shot_frame,
            camera: shot.camera_at(shot_frame).map(|c| c.id().to_owned()),
            camera_selection: if !shot.camera_cuts.is_empty() {
                CameraSelection::PlacementCut
            } else if shot.camera.is_some() {
                CameraSelection::DetailDefault
            } else {
                CameraSelection::Identity
            },
            source: shot.source.clone(),
            source_frame: shot.source.as_ref().map(|_| shot.source_in + shot_frame),
            overlays: self
                .active_overlays(frame)
                .map(|(_, overlay, local_frame)| OverlayFrameRequest {
                    detail: overlay.detail.clone(),
                    local_frame,
                })
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FrameRate;

    fn movie(source_in: u32, duration: u32) -> Shot {
        Shot {
            source: Some("cut.mov".into()),
            source_in,
            background: None,
            ..Shot::black(duration)
        }
    }

    #[test]
    fn a_shot_runs_on_its_own_clock_wherever_it_stands() -> Result<()> {
        let mut film = Project::of(
            [24, 16],
            FrameRate(30, 1),
            vec![movie(17, 4), Shot::black(5)],
        );
        assert_eq!(film.duration()?, 9);
        let request = film.request(1)?;
        assert_eq!((request.shot_frame, request.source_frame), (1, Some(18)));
        let request = film.request(5)?;
        assert_eq!((request.shot_frame, request.source_frame), (1, None));
        assert_eq!(request.source, None);
        film.shots.swap(0, 1);
        assert_eq!(film.request(6)?.source_frame, Some(18));
        assert!(film.request(9).is_err());
        Ok(())
    }

    #[test]
    fn a_shot_has_either_a_movie_or_a_background_and_trims_only_a_movie() {
        let refuse = |shot, message: &str| {
            let film = Project::of([24, 16], FrameRate(30, 1), vec![shot, Shot::black(5)]);
            let error = film.validate().unwrap_err().to_string();
            assert!(error.contains(message), "{error}");
        };
        let neither = Shot {
            background: None,
            ..Shot::black(3)
        };
        refuse(neither, "exactly one of source or background");
        let both = Shot {
            source: Some("cut.mov".into()),
            ..Shot::black(3)
        };
        refuse(both, "exactly one of source or background");
        let trimmed = Shot {
            source_in: 1,
            ..Shot::black(3)
        };
        refuse(trimmed, "source_in requires a media source");
        refuse(movie(u32::MAX, 3), "source range overflow");
    }
}
