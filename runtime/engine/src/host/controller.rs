//! The UI thread polls the worker. Displaying intermediate scrub results never blocks pointer input.
use super::sound::Sound;
use crate::{
    Frame, FrameRate, RenderFidelity, export,
    render_runtime::RenderSize,
    render_snapshot::RasterTarget,
    transport::{ComposedFrameCache, ExportJob, Transport},
};
use anyhow::{Context, Result};
use std::{
    ops::Range,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

// Mild picture overload drops frames against the sound clock. A longer stall
// holds the mix instead of letting the rest of the edit elapse unseen.
const MAX_AUDIO_LEAD: u64 = export::SAMPLE_RATE as u64 / 4;
/// A pointer that is held but hasn't moved for so long gets the finished frame.
const REST: Duration = Duration::from_millis(150);

fn due_frame(fps: FrameRate, sample: u64, duration: u32) -> u32 {
    fps.frame_at_sample(sample, duration)
}

fn picture_limit(fps: FrameRate, shown: u32, shot_end: u32, duration: u32) -> Result<u64> {
    let position = export::sample_boundary(fps, shown)?;
    let two_frames = export::sample_boundary(fps, shown.saturating_add(2).min(duration))?;
    // Allow the device one frame across a cut for normal presentation jitter.
    let after_cut = export::sample_boundary(fps, shot_end.saturating_add(1).min(duration))?;
    Ok(position
        .saturating_add(MAX_AUDIO_LEAD)
        .max(two_frames)
        .min(after_cut))
}

#[derive(PartialEq, Eq)]
enum Mode {
    Parked,
    Dragging,
    Starting,
    Playing,
}

pub struct Controller {
    duration: u32,
    fps: FrameRate,
    mode: Mode,
    loop_playback: bool,
    playback_range: Range<u32>,
    pub cursor: u32,
    pub displayed: Option<u32>,
    transport: Option<Transport>,
    picture_size: RenderSize,
    picture_target: Option<RasterTarget>,
    picture_target_generation: u64,
    sound: Option<Sound>,
    seeking: Option<Seek>,
    upcoming: Option<Frame>,
    playback_target_pending: bool,
    /// The pictures of this playback may be drafts.
    playback_drafts: bool,
    /// The parked picture is a Draft of a path-traced scene and its Final may still arrive.
    awaiting_final: bool,
    /// The picture last handed to the host is a Draft.
    draft_shown: bool,
    /// When the pointer moved the cursor last, unless the finished frame is asked for since.
    dragged: Option<Instant>,
}

/// A picture that is on its way.
#[derive(Clone, Copy)]
struct Seek {
    frame: u32,
    /// The cursor stays there. The picture is finished, and a Final can follow it.
    lands: bool,
}

impl Controller {
    #[cfg(test)]
    pub(crate) fn hold_worker_for_test(&self) -> Result<(mpsc::Sender<()>, mpsc::Receiver<()>)> {
        self.transport
            .as_ref()
            .context("transport is not open")?
            .hold_for_test()
    }

    pub(super) fn advance_metadata(&mut self, revision: u64) -> Result<()> {
        self.transport
            .as_mut()
            .context("transport is not open")?
            .advance_metadata(revision);
        if let Some(picture) = &mut self.upcoming {
            picture.trace.revision = revision;
        }
        Ok(())
    }

    pub(super) fn accepts_media_revision(&self, revision: u64) -> bool {
        self.transport
            .as_ref()
            .is_some_and(|transport| transport.accepts_media_revision(revision))
    }
    pub fn new(duration: u32, fps: FrameRate) -> Self {
        Self {
            duration,
            fps,
            mode: Mode::Parked,
            loop_playback: false,
            playback_range: 0..duration,
            cursor: 0,
            displayed: None,
            transport: None,
            picture_size: RenderSize::Native,
            picture_target: None,
            picture_target_generation: 0,
            sound: None,
            seeking: None,
            upcoming: None,
            playback_target_pending: false,
            playback_drafts: false,
            awaiting_final: false,
            draft_shown: false,
            dragged: None,
        }
    }
    pub fn reopened(
        duration: u32,
        fps: FrameRate,
        cursor: u32,
        worker: Transport,
        sound: Option<Sound>,
        parked: &Frame,
    ) -> Self {
        Self {
            cursor,
            displayed: Some(cursor),
            transport: Some(worker),
            sound,
            // The new transport follows the parked Draft it just delivered with its Final.
            awaiting_final: parked.trace.graphics.path_traced_draft > 0,
            draft_shown: parked.render.fidelity == RenderFidelity::Draft,
            ..Self::new(duration, fps)
        }
    }

    pub fn ready(&self) -> bool {
        self.transport.is_some() && self.sound.is_some()
    }
    pub fn playing(&self) -> bool {
        self.mode == Mode::Playing
    }
    pub fn wants_play(&self) -> bool {
        matches!(self.mode, Mode::Starting | Mode::Playing)
    }
    pub(super) fn loop_playback(&self) -> bool {
        self.loop_playback
    }
    pub fn set_loop_playback(&mut self, enabled: bool) {
        self.loop_playback = enabled;
    }
    pub fn dragging(&self) -> bool {
        self.mode == Mode::Dragging
    }
    /// Whether a picture that was asked for is still on its way.
    pub fn seeking(&self) -> bool {
        self.seeking.is_some()
    }

    /// A parked trace still has a replacement for the picture just returned.
    /// A one-reply host can wait for it while it keeps servicing new requests.
    pub fn refining(&self) -> bool {
        self.awaiting_final && crate::Engine::path_trace_unavailable().is_none()
    }
    pub fn sample(&self) -> u64 {
        self.sound.as_ref().map_or(0, Sound::current_sample)
    }
    pub fn picture_hold_samples(&self) -> u64 {
        self.sound.as_ref().map_or(0, Sound::picture_hold_samples)
    }

    pub fn take_audio_levels(&self) -> [f32; 2] {
        self.sound
            .as_ref()
            .map_or([0.0; 2], Sound::take_audio_levels)
    }

    pub(super) fn bind_transport(&mut self, worker: Transport) {
        self.transport = Some(worker);
    }

    pub fn attach_transport(&mut self, worker: Transport) -> Result<()> {
        self.bind_transport(worker);
        if self.mode == Mode::Starting {
            self.play_command()
        } else {
            self.seek(self.cursor, self.dragging())
        }
    }
    pub(super) fn picture_size(&self) -> RenderSize {
        self.picture_size
    }

    pub(super) fn picture_target(&self) -> Option<RasterTarget> {
        self.picture_target
            .or_else(|| self.transport.as_ref().map(Transport::native_target))
    }

    pub(super) fn picture_target_generation(&self) -> u64 {
        self.picture_target_generation
    }

    pub(super) fn set_picture_target(&mut self, size: RenderSize, target: RasterTarget) {
        if self.picture_target() != Some(target) {
            self.picture_target_generation += 1;
        }
        self.picture_size = size;
        self.picture_target = Some(target);
    }

    /// Replace playback lookahead at the presented position while retaining the audio clock.
    pub fn refresh_playback_picture(&mut self, awaiting: Option<u32>) -> Result<()> {
        self.upcoming = None;
        let start = if self.playing() {
            awaiting.or(self.displayed).unwrap_or(self.cursor)
        } else {
            self.cursor
        };
        if let Some(worker) = &self.transport {
            worker.play_sized(start..self.playback_range.end, self.playback_target())?;
            self.playback_target_pending = true;
        }
        Ok(())
    }

    fn playback_target(&self) -> RasterTarget {
        self.picture_target()
            .expect("open transport")
            .with_draft(self.playback_drafts)
    }

    pub fn frame_cache(&self) -> Option<ComposedFrameCache> {
        self.transport.as_ref().map(Transport::frame_cache)
    }

    pub(super) fn request_artwork_preview(
        &self,
        revision: u64,
        patch: std::sync::Arc<crate::render::ncf::ArtworkPatch>,
        frame: u32,
        draft: bool,
    ) -> Result<Option<mpsc::Receiver<Result<Frame>>>> {
        let transport = self.transport.as_ref().context("transport is not open")?;
        let target = self.picture_target().expect("open transport");
        transport.request_artwork_preview(revision, patch, frame, target.with_draft(draft))
    }

    /// Detach the parked device only when the successor has passed validation.
    pub fn take_sound(&mut self) -> Option<Sound> {
        let mut sound = self.sound.take()?;
        sound.pause();
        Some(sound)
    }

    pub fn attach_sound(&mut self, sound: Sound) {
        self.sound = Some(sound);
    }

    pub(super) fn audition_from(&mut self, sample: u64) -> Result<()> {
        self.sound
            .as_mut()
            .context("audio output is not open")?
            .audition_from(sample)
    }

    pub(super) fn stop_audition(&mut self) {
        if let Some(sound) = &mut self.sound {
            sound.stop_audition();
        }
    }

    pub(super) fn retire_audition(&mut self) {
        if let Some(sound) = &mut self.sound {
            sound.retire_audition();
        }
    }

    fn pause_sound(&mut self) {
        if let Some(sound) = &mut self.sound {
            sound.pause();
        }
    }

    fn pause_output(&mut self) {
        self.pause_sound();
        self.pause_picture();
    }

    fn pause_picture(&mut self) {
        if let Some(worker) = &self.transport {
            worker.pause();
        }
        self.upcoming = None;
        self.playback_target_pending = false;
        self.seeking = None;
        self.awaiting_final = false;
    }
    fn seek(&mut self, frame: u32, draft: bool) -> Result<()> {
        let lands = !draft && !self.dragging();
        if let Some(worker) = &self.transport {
            let target = self.picture_target().expect("open transport");
            worker.seek_sized(frame, target.with_draft(draft), lands)?;
            self.seeking = Some(Seek { frame, lands });
            self.awaiting_final = false;
        }
        Ok(())
    }
    fn play_command(&mut self) -> Result<()> {
        if let Some(worker) = &self.transport {
            worker.play_sized(self.cursor..self.playback_range.end, self.playback_target())?;
        }
        Ok(())
    }
    /// A remote client can request pixels even when the cursor is already there.
    /// While its pointer moves, it can permit a draft.
    pub fn seek_exact(&mut self, frame: u32, draft: bool) -> Result<()> {
        self.park_for_external_picture(frame);
        self.seek(frame, draft)?;
        if let Some(sound) = &mut self.sound {
            sound.stop_audition();
            sound.clear_audio_levels();
        }
        Ok(())
    }

    /// Redraw the parked picture after a presentation-only change.
    pub fn refresh_parked_picture(&mut self) -> Result<()> {
        self.park_for_external_picture(self.cursor);
        self.seek(self.cursor, false)
    }

    /// Park at a frame being rendered independently of the playback transport.
    pub fn park_for_external_picture(&mut self, frame: u32) {
        if self.wants_play() {
            self.pause_sound();
        }
        self.pause_picture();
        self.mode = Mode::Parked;
        self.cursor = frame;
        self.awaiting_final = false;
    }

    /// Play to the end. The pictures may be drafts, and the frame that it stops
    /// at is finished.
    pub fn play_at(&mut self, frame: u32) -> Result<()> {
        self.play_in(frame, 0..self.duration, true)
    }

    pub(super) fn play_in(&mut self, frame: u32, range: Range<u32>, drafts: bool) -> Result<()> {
        self.pause_output();
        self.playback_range = range;
        self.playback_drafts = drafts;
        self.start_pass(frame)
    }

    fn start_pass(&mut self, frame: u32) -> Result<()> {
        self.cursor = frame;
        self.mode = Mode::Starting;
        self.play_command()
    }

    pub fn pause(&mut self) {
        self.pause_output();
        self.mode = Mode::Parked;
        self.cursor = self.displayed.unwrap_or(self.cursor);
    }

    pub(crate) fn export_mp4(
        &mut self,
        path: PathBuf,
        audio: Option<PathBuf>,
        policy: crate::render_policy::RenderPolicy,
    ) -> Result<ExportJob> {
        self.pause();
        self.transport
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("transport is not open"))?
            .export_mp4_with_policy(path, audio, policy)
    }

    pub fn toggle(&mut self) -> Result<()> {
        if self.wants_play() {
            self.park(self.displayed.unwrap_or(self.cursor))
        } else {
            let start = if self.cursor == self.duration - 1 {
                0
            } else {
                self.cursor
            };
            self.play_at(start)
        }
    }
    /// The final landing frame supersedes any outstanding intermediate scrub.
    pub fn park(&mut self, target: u32) -> Result<()> {
        let target = target.min(self.duration - 1);
        if self.mode == Mode::Parked
            && self.cursor == target
            && (self.awaiting_final
                || (self.seeking).is_some_and(|seek| seek.lands && seek.frame == target))
        {
            return Ok(());
        }
        self.pause_output();
        self.mode = Mode::Parked;
        self.cursor = target;
        // Playing or dragging can end on a draft, and nothing better is on its way: the transport
        // finishes a picture only for a frame it was parked on. Ask for the frame again.
        if self.displayed != Some(self.cursor) || self.draft_shown {
            self.seek(self.cursor, false)?;
        }
        Ok(())
    }
    pub fn step(&mut self, delta: i32) -> Result<()> {
        let current = if self.playing() {
            self.displayed.unwrap_or(self.cursor)
        } else {
            self.cursor
        };
        self.park(current.saturating_add_signed(delta).min(self.duration - 1))
    }
    pub fn begin_drag(&mut self, target: u32) -> Result<()> {
        self.pause_output();
        self.mode = Mode::Dragging;
        self.dragged = Some(Instant::now());
        self.drag(target)
    }
    pub fn drag(&mut self, target: u32) -> Result<()> {
        let target = target.min(self.duration - 1);
        if self.cursor != target {
            self.cursor = target;
            self.dragged = Some(Instant::now());
        }
        if self.seeking.is_none() && self.displayed != Some(self.cursor) {
            self.seek(self.cursor, true)?;
        }
        Ok(())
    }

    /// Retain one future picture and use the audio device clock to choose when it is due.
    pub fn poll(&mut self) -> Result<Option<Frame>> {
        let frame = self.next_picture()?;
        if let Some(frame) = &frame {
            self.playback_target_pending = false;
            self.draft_shown = frame.render.fidelity == RenderFidelity::Draft;
        }
        Ok(frame)
    }

    fn next_picture(&mut self) -> Result<Option<Frame>> {
        if self.wants_play()
            && let Some(sound) = &self.sound
        {
            sound.check()?;
        }
        let Some(worker) = &self.transport else {
            return Ok(None);
        };
        match self.mode {
            Mode::Parked | Mode::Dragging => {
                if self.seeking.is_none() && !self.awaiting_final {
                    let rests = |moved: &mut Instant| moved.elapsed() >= REST;
                    if self.dragging() && self.draft_shown && self.dragged.take_if(rests).is_some()
                    {
                        self.seek(self.cursor, false)?;
                    }
                    return Ok(None);
                }
                let Some(frame) = worker.try_next()? else {
                    return Ok(None);
                };
                let seek = self.seeking.take();
                // The transport can follow a parked Draft with progressive samples and a Final.
                let paint = &frame.trace.graphics;
                self.awaiting_final = seek.map_or(self.awaiting_final, |seek| seek.lands)
                    && (paint.path_traced_draft > 0 || paint.path_traced_preview > 0);
                if self.dragging() && self.cursor != frame.trace.request.timeline_frame {
                    self.seek(self.cursor, true)?;
                }
                Ok(Some(frame))
            }
            Mode::Starting => {
                if self.sound.is_none() {
                    return Ok(None);
                }
                worker.try_next()
            }
            Mode::Playing => {
                let sample = self.sample();
                let end = self.playback_range.end;
                if !self.playback_target_pending
                    && self.displayed == Some(end - 1)
                    && sample >= export::sample_boundary(self.fps, end)?
                {
                    if self.loop_playback {
                        // The mix is held at the end until the next pass is presented.
                        self.upcoming = None;
                        self.start_pass(self.playback_range.start)?;
                    } else {
                        self.park(end - 1)?;
                    }
                    return Ok(None);
                }
                let target = due_frame(self.fps, sample, end);
                worker.skip_before(target);
                let mut due = None;
                loop {
                    if self.upcoming.is_none() {
                        self.upcoming = worker.try_next()?;
                    }
                    let Some(next) = self.upcoming.as_ref() else {
                        break;
                    };
                    let frame = next.trace.request.timeline_frame;
                    if frame > target {
                        break;
                    }
                    due = self.upcoming.take();
                    if worker.starts_shot(frame) {
                        break;
                    }
                }
                Ok(due)
            }
        }
    }

    pub fn receiving(&mut self, number: u32) {
        self.displayed = Some(number);
        if self.playing() {
            self.cursor = number;
        }
    }

    /// Start sound only after the picture for the requested start point reached present().
    pub fn after_present(&mut self, new_picture: bool) -> Result<()> {
        if new_picture
            && self.wants_play()
            && let Some(shown) = self.displayed
            && let Some(worker) = &self.transport
            && let Some(sound) = &mut self.sound
        {
            sound.allow_through(picture_limit(
                self.fps,
                shown,
                worker.shot_end(shown),
                self.playback_range.end,
            )?);
            if self.mode == Mode::Starting && shown == self.cursor {
                sound.play_from(export::sample_boundary(self.fps, shown)?);
                self.mode = Mode::Playing;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_deadlines_use_exact_frame_boundaries_and_limit_lead_at_a_cut() -> Result<()> {
        let ntsc = FrameRate(30_000, 1001);
        for n in 1..100 {
            let at = export::sample_boundary(ntsc, n)?;
            assert_eq!(due_frame(ntsc, at, 120), n);
            assert_eq!(due_frame(ntsc, at - 1, 120), n - 1);
        }
        let fps = FrameRate(30, 1);
        let at = |n| export::sample_boundary(fps, n);
        assert_eq!(picture_limit(fps, 10, 42, 240)?, at(10)? + MAX_AUDIO_LEAD);
        assert_eq!(picture_limit(fps, 139, 141, 240)?, at(142)?);
        assert!(picture_limit(fps, 141, 240, 240)? > at(142)?);
        assert_eq!(picture_limit(fps, 239, 240, 240)?, at(240)?);
        assert_eq!(due_frame(fps, at(240)?, 240), 239);
        // The playback range may end well before the next cut or the film's end.
        assert_eq!(picture_limit(fps, 22, 42, 24)?, at(24)?);
        assert_eq!(due_frame(fps, at(24)?, 24), 23);
        Ok(())
    }
}
