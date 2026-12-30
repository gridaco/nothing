//! Capture actual movie texture presentations during one uninterrupted native Play action.
use anyhow::{Result, ensure};
use nothing_engine::{Project, export};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

// Time since Space was sent, picture frame, painted cursor, callback sample, Play intent.
type Present = (u64, u32, u32, u64, bool);

#[derive(Clone, Copy, Default, clap::ValueEnum, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Trigger {
    #[default]
    Filmstrip,
    FirstUsable,
}

impl Trigger {
    pub fn ready(
        self,
        transport_ready: bool,
        picture_presented: bool,
        loading_strip: bool,
    ) -> bool {
        transport_ready
            && picture_presented
            && (!loading_strip || matches!(self, Self::FirstUsable))
    }
}

/// One record per movie texture upload, including the opening picture.
/// Serialize after the trial, away from the presentation clock.
#[derive(serde::Serialize)]
pub struct Picture {
    frame: u32,
    size: [u32; 2],
    cached: bool,
    target: Option<[u32; 2]>,
    readback: Option<[u32; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    spatial: Option<&'static str>,
    render: nothing_engine::render_policy::RenderMetadata,
    diagnostics: Vec<nothing_engine::render_policy::RenderDiagnostic>,
}

impl From<nothing_engine::Frame> for Picture {
    fn from(frame: nothing_engine::Frame) -> Self {
        let stats = &frame.trace.graphics;
        Self {
            frame: frame.trace.request.timeline_frame,
            size: frame.size,
            // A cache hit has actual image dimensions but no new render or readback.
            cached: frame.trace.reused_composite,
            target: (!frame.trace.reused_composite)
                .then_some(frame.trace.graphics.final_target_size),
            readback: (!frame.trace.reused_composite).then_some(frame.trace.graphics.readback_size),
            spatial: if stats.n3_final > 0 {
                Some("n3-final")
            } else if stats.n3_warmup > 0 {
                Some("n3-warmup")
            } else if stats.n3_live > 0 {
                Some("n3-live")
            } else if stats.path_traced_draft > 0 {
                Some("raster")
            } else if stats.path_traced_preview > 0 {
                Some("progressive")
            } else if stats.path_traced_final > 0 {
                Some("cycles-final")
            } else {
                None
            },
            render: frame.render,
            diagnostics: frame.diagnostics,
        }
    }
}

pub struct PlaybackTrial {
    start: Instant,
    trigger: Trigger,
    open_to_play: Duration,
    thumbnails_at_play: u32,
    initial_hold_samples: u64,
    presents: Vec<Present>,
}

impl PlaybackTrial {
    pub fn new(
        trigger: Trigger,
        opened: Instant,
        thumbnails_at_play: u32,
        initial_hold_samples: u64,
    ) -> Self {
        let start = Instant::now();
        Self {
            start,
            trigger,
            open_to_play: start.duration_since(opened),
            thumbnails_at_play,
            initial_hold_samples,
            presents: vec![],
        }
    }

    pub fn presented(&mut self, frame: u32, cursor: u32, sample: u64, wants_play: bool) {
        self.presents
            .push((self.elapsed_us(), frame, cursor, sample, wants_play));
    }

    pub fn elapsed_us(&self) -> u64 {
        self.start.elapsed().as_micros() as u64
    }

    pub fn finished(
        &self,
        duration: u32,
        displayed: Option<u32>,
        wants_play: bool,
    ) -> Result<bool> {
        let last_us = self.presents.last().map_or(0, |p| p.0);
        ensure!(
            self.presents.is_empty() || wants_play || displayed == Some(duration - 1),
            "playback trial stopped before EOF at {displayed:?}"
        );
        ensure!(
            Duration::from_micros(self.elapsed_us() - last_us) < Duration::from_secs(60),
            "playback trial stalled after {:?} (playing={wants_play})",
            self.presents.last()
        );
        Ok(!self.presents.is_empty() && displayed == Some(duration - 1) && !wants_play)
    }

    pub fn report(&self, project: &Project, end_us: u64, hold_samples: u64) -> Result<Value> {
        let mut shots = vec![];
        let mut start = 0;
        let mut first = 0;
        let origin = self.presents.first().map(|p| p.0);
        for shot in &project.shots {
            let end = start + shot.duration;
            let until = first + self.presents[first..].partition_point(|p| p.1 < end);
            let mut count = 0;
            let mut on_audio_time = 0;
            let mut by_wall_deadline = 0;
            let mut next = start;
            let mut largest_skip = 0;
            let mut longest_hold = 0;
            let mut first_play_us = None;
            let mut last_play_us = None;
            for (i, &(us, frame, _, sample, playing)) in
                self.presents[first..until].iter().enumerate()
            {
                // The single parked picture uploaded after an early audio EOF is visible
                // evidence of a jump. Keep it in the trace, outside the playback score.
                if !playing {
                    continue;
                }
                largest_skip = largest_skip.max(frame.saturating_sub(next));
                if frame < next {
                    continue;
                }
                next = frame + 1;
                count += 1;
                first_play_us.get_or_insert(us);
                last_play_us = Some(us);
                let start_sample = export::sample_boundary(project.fps, frame)?;
                let end_sample = export::sample_boundary(project.fps, next)?;
                on_audio_time += u32::from((start_sample..end_sample).contains(&sample));
                let elapsed = u128::from(us - origin.unwrap());
                by_wall_deadline += u32::from(
                    elapsed * u128::from(project.fps.0)
                        < u128::from(next) * u128::from(project.fps.1) * 1_000_000,
                );
                // Re-uploading the same address does not end the visible hold.
                let next_us = self.presents[first + i + 1..]
                    .iter()
                    .find(|p| p.1 != frame)
                    .map_or(end_us, |p| p.0);
                longest_hold = longest_hold.max(next_us.saturating_sub(us));
            }
            shots.push(json!({
                "span":[start,end], "presented_during_play":count,
                "within_audio_slot":on_audio_time, "by_wall_deadline":by_wall_deadline,
                "longest_unpresented_run":largest_skip.max(end-next),
                "longest_picture_hold_us":longest_hold,
                "first_play_present_us":first_play_us, "last_play_present_us":last_play_us
            }));
            start = end;
            first = until;
        }
        Ok(json!({
            "trigger": self.trigger,
            "project_open_to_play_ms": self.open_to_play.as_secs_f64() * 1000.,
            "thumbnails_at_play": self.thumbnails_at_play,
            "thumbnails_expected": project.duration()?.min(20),
            "space_to_first_play_picture_us":origin, "space_to_parked_end_us":end_us,
            "picture_hold_audio_samples":hold_samples - self.initial_hold_samples,
            "largest_visible_frame_step":self.presents.windows(2).map(|w| w[1].1.abs_diff(w[0].1)).max(),
            "final_picture_arrived_while_parked":self.presents.last().is_some_and(|p| !p.4 && p.1 + 1 == start),
            "presents_us_frame_cursor_audio_sample_wants_play":self.presents, "shots":shots,
            "boundary":"SDL present return for a newly uploaded movie texture. Wall deadlines start at first Play picture; audio slots use the 48 kHz callback clock. Parked EOF pictures are recorded separately from playing pictures."
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    use nothing_engine::{FrameRate, Shot};

    #[test]
    fn only_first_usable_can_overlap_thumbnail_loading() {
        let args =
            super::super::Args::try_parse_from(["player", "--playback-trial", "--report", "out"])
                .unwrap();
        let default = args.playback_start.unwrap_or_default();
        assert!(!default.ready(true, true, true));
        assert!(default.ready(true, true, false));
        let early = Trigger::FirstUsable;
        assert!(!early.ready(false, true, true));
        assert!(!early.ready(true, false, true));
        assert!(early.ready(true, true, true));
        assert!(early.ready(true, true, false));
        assert!(
            super::super::Args::try_parse_from(["player", "--playback-start", "first-usable"])
                .is_err()
        );
        assert!(super::super::Args::try_parse_from(["player", "--mute-monitor"]).is_err());
    }

    #[test]
    fn a_pause_after_play_begins_invalidates_the_trial() -> Result<()> {
        let mut trial = PlaybackTrial::new(Trigger::FirstUsable, Instant::now(), 0, 0);
        assert!(!trial.finished(8, Some(0), false)?);
        trial.presented(0, 0, 0, true);
        assert!(!trial.finished(8, Some(0), true)?);
        assert!(trial.finished(8, Some(0), false).is_err());
        assert!(trial.finished(8, Some(7), false)?);
        Ok(())
    }

    #[test]
    fn duplicate_uploads_do_not_shorten_holds_across_cuts_or_at_eof() -> Result<()> {
        let project = Project::of([16, 16], FrameRate(20, 1), vec![Shot::black(1); 2]);
        let trial = PlaybackTrial {
            presents: vec![
                (0, 0, 0, 0, true),
                (1_000, 0, 0, 0, true),
                (50_000, 1, 1, 2400, true),
                (51_000, 1, 1, 2400, true),
                (80_000, 1, 1, 4800, false),
            ],
            ..PlaybackTrial::new(Trigger::FirstUsable, Instant::now(), 2, 0)
        };
        let result = trial.report(&project, 100_000, 0)?;
        for shot in result["shots"].as_array().unwrap() {
            assert_eq!(shot["longest_picture_hold_us"], 50_000);
            assert_eq!(shot["presented_during_play"], 1);
        }
        Ok(())
    }

    #[test]
    fn an_eof_park_cannot_count_as_playing_the_last_shot() -> Result<()> {
        let project = Project::of([16, 16], FrameRate(10, 1), vec![Shot::black(3); 2]);
        let trial = PlaybackTrial {
            presents: vec![
                (50_000, 0, 0, 0, true),
                (170_000, 1, 1, 4_800, true),
                (650_000, 5, 5, 28_800, false),
            ],
            ..PlaybackTrial::new(Trigger::FirstUsable, Instant::now(), 2, 480)
        };
        let result = trial.report(&project, 650_000, 960)?;
        assert_eq!(result["trigger"], "first-usable");
        assert_eq!(result["thumbnails_at_play"], 2);
        assert_eq!(result["thumbnails_expected"], 6);
        assert_eq!(result["picture_hold_audio_samples"], 480);
        assert_eq!(result["largest_visible_frame_step"], 4);
        assert_eq!(result["final_picture_arrived_while_parked"], true);
        assert_eq!(result["shots"][0]["longest_picture_hold_us"], 480_000);
        assert_eq!(result["shots"][0]["within_audio_slot"], 2);
        assert_eq!(result["shots"][1]["presented_during_play"], 0);
        assert_eq!(result["shots"][1]["longest_unpresented_run"], 3);
        assert!(result["shots"][1]["last_play_present_us"].is_null());
        Ok(())
    }
}
