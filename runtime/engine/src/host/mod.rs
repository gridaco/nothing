//! Read-only viewer state. Native and embedded presenters use the same audio clock.
mod controller;
mod sound;

pub use controller::Controller;
pub use sound::{PreparedSound, Sound};

use crate::{
    AuthoringDocument, Engine, Frame, RevisionChange,
    graphics::PreparedAssets,
    inspect::Inspection,
    preview::{ClipThumbnails, Filmstrip, Thumbnail},
    project_watch::ProjectInputs,
    render_policy::RenderPolicy,
    render_runtime::RenderSize,
    render_snapshot::RasterTarget,
    transport::{ComposedFrameCache, ExportJob, FrameCacheStats, Transport},
};
use anyhow::{Context, Result, ensure};
use std::{
    ops::Range,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

/// What whoever opens a project decides about its pictures.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct OpenOptions {
    pub render_policy: RenderPolicy,
    /// Whether the shaders of the project may run. A shader is a program, so
    /// none runs unless somebody who trusts the project says so.
    pub allow_shaders: bool,
}

impl From<RenderPolicy> for OpenOptions {
    fn from(render_policy: RenderPolicy) -> Self {
        Self {
            render_policy,
            ..Default::default()
        }
    }
}

/// The document and dependency observations are immutable and can be shared with
/// a reload worker while the original transport continues to present frames.
pub struct ProjectSnapshot {
    pub document: AuthoringDocument,
    pub inputs: ProjectInputs,
    pub revision: u64,
    pub render_policy: RenderPolicy,
    pub(crate) assets: Arc<PreparedAssets>,
    audio_preparations: Arc<AtomicU64>,
    /// Whether the shaders may run in the revisions that come next. All
    /// revisions of a session share this. The project of each says what holds
    /// for that one.
    allow_shaders_next: Arc<AtomicBool>,
}

impl ProjectSnapshot {
    pub fn load(path: &Path, revision: u64) -> Result<Arc<Self>> {
        Self::load_with(path, revision, OpenOptions::default())
    }

    pub fn load_with(path: &Path, revision: u64, options: OpenOptions) -> Result<Arc<Self>> {
        let (mut document, inputs) = ProjectInputs::load(path)?;
        document.project.allow_shaders = options.allow_shaders;
        let assets = PreparedAssets::prepare(&document.project, None, &inputs)
            .map_err(|error| error.context(inputs.clone()))?;
        Self::from_prepared(document, inputs, revision, options.render_policy, assets)
    }

    fn from_prepared(
        document: AuthoringDocument,
        inputs: ProjectInputs,
        revision: u64,
        render_policy: RenderPolicy,
        assets: PreparedAssets,
    ) -> Result<Arc<Self>> {
        inputs
            .check()
            .map_err(|error| error.context(inputs.clone()))?;
        Ok(Arc::new(Self {
            allow_shaders_next: Arc::new(AtomicBool::new(document.project.allow_shaders)),
            document,
            inputs,
            revision,
            render_policy,
            assets: Arc::new(assets),
            audio_preparations: Arc::default(),
        }))
    }

    /// Let the shaders of the project run from the next revision on.
    pub fn allow_shaders(&self) {
        self.allow_shaders_next.store(true, Ordering::Relaxed);
    }

    /// Whether the next revision runs shaders that this one may not run.
    pub(crate) fn has_new_consent(&self) -> bool {
        self.allow_shaders_next.load(Ordering::Relaxed) && !self.document.project.allow_shaders
    }

    fn native_picture_only(&self) -> bool {
        let project = &self.document.project;
        matches!(project.shots.as_slice(), [shot] if shot.scene_3d().is_some())
            && self
                .document
                .standalone_scene()
                .and_then(|scene| scene.viewport().ok().flatten())
                .is_some_and(|viewport| viewport != project.size.map(f64::from))
    }

    pub fn prepare_sound(&self) -> Result<PreparedSound> {
        PreparedSound::prepare(&self.document.project, &self.audio_preparations).map_err(|error| {
            crate::render_policy::into_failure(error, "audio_prepare_failed", "prepare")
        })
    }

    pub fn open_transport(&self) -> Result<Transport> {
        Transport::open_with_assets(
            self.document.project.clone(),
            self.revision,
            Some(Arc::clone(&self.assets)),
            self.render_policy,
        )
    }

    pub fn open_filmstrip(&self, width: u32) -> Result<Filmstrip> {
        Filmstrip::open_with_assets(
            self.document.project.clone(),
            width,
            Default::default(),
            Arc::clone(&self.assets),
            self.render_policy,
        )
    }
}

pub struct PreparedSnapshot {
    pub snapshot: Arc<ProjectSnapshot>,
    pub inspection: Inspection,
    pub transport: Transport,
    pub sound: PreparedSound,
}

impl PreparedSnapshot {
    fn prepare(
        snapshot: Arc<ProjectSnapshot>,
        reusable_sound: Option<PreparedSound>,
    ) -> Result<Self> {
        let prepare = || {
            let inspection = snapshot.document.inspection()?;
            let sound = match reusable_sound {
                Some(sound) => sound,
                None => snapshot.prepare_sound()?,
            };
            let transport = snapshot.open_transport()?;
            Ok::<_, anyhow::Error>((inspection, sound, transport))
        };
        let (inspection, sound, transport) =
            prepare().map_err(|error| error.context(snapshot.inputs.clone()))?;
        Ok(Self {
            snapshot,
            inspection,
            sound,
            transport,
        })
    }

    pub fn load(path: &Path, revision: u64) -> Result<Self> {
        Self::prepare(ProjectSnapshot::load(path, revision)?, None)
    }

    pub(crate) fn load_opening(
        path: &Path,
        options: OpenOptions,
        frame: u32,
        size: RenderSize,
        publish: impl FnOnce(Option<Frame>) -> Result<()>,
    ) -> Result<Self> {
        let mut media = crate::render::ncf::OpeningMedia::default();
        let (mut document, inputs) = ProjectInputs::load_opening(path, &mut media)?;
        document.project.allow_shaders = options.allow_shaders;
        let policy = options.render_policy;
        let prepare = || {
            crate::media::process::check()?;
            let project = &document.project;
            media.require_full_for_direct_movies(project);
            // The normal transport can use finished spatial renders. Keep those
            // projects on its established presentation path.
            let spatial = project.shots.iter().any(|shot| shot.scene_3d().is_some());
            let duration = project.duration()?;
            let opening = RasterTarget::resolve(project, size)
                .ok()
                .filter(|_| !spatial && project.exposure.is_none() && frame < duration)
                .and_then(|target| {
                    PreparedAssets::prepare_opening(project, frame)
                        .ok()
                        .map(|assets| (target, assets))
                });
            let Some((target, mut assets)) = opening else {
                publish(None)?;
                media.finish()?;
                return PreparedAssets::prepare(project, None, &inputs);
            };
            let sources = assets.profiles.clone();
            let picture = Engine::new_with_sources(project.clone(), &assets, sources, policy)
                .and_then(|mut engine| engine.render_at_size(frame, target))
                .ok()
                .filter(|_| !media.sampling_failed());
            media.release_samples();
            inputs.check()?;
            crate::media::process::check()?;
            publish(picture)?;
            media.finish()?;
            assets.finish_opening(project)?;
            crate::media::process::check()?;
            Ok(assets)
        };
        let assets = prepare().map_err(|error: anyhow::Error| error.context(inputs.clone()))?;
        Self::prepare(
            ProjectSnapshot::from_prepared(document, inputs, 0, policy, assets)?,
            None,
        )
    }

    pub fn reload(
        path: &Path,
        previous: &ProjectSnapshot,
        previous_sound: Option<&PreparedSound>,
    ) -> Result<(RevisionChange, Self)> {
        let (document, inputs) =
            ProjectInputs::load_candidate(path, None, Some(&previous.document))?;
        Self::candidate(document, inputs, previous, previous_sound)
    }

    pub(crate) fn candidate(
        mut document: AuthoringDocument,
        inputs: ProjectInputs,
        previous: &ProjectSnapshot,
        previous_sound: Option<&PreparedSound>,
    ) -> Result<(RevisionChange, Self)> {
        let allow_shaders_next = Arc::clone(&previous.allow_shaders_next);
        document.project.allow_shaders = allow_shaders_next.load(Ordering::Relaxed);
        let change = RevisionChange::between(
            previous.revision,
            &previous.document,
            &previous.inputs,
            &document,
            &inputs,
        )?;
        let sound = previous_sound
            .filter(|_| change.damage.audio.is_empty())
            .cloned();
        let assets = PreparedAssets::prepare(
            &document.project,
            Some((&previous.assets, &previous.inputs)),
            &inputs,
        )
        .map_err(|error| error.context(inputs.clone()))?;
        let snapshot = Arc::new(ProjectSnapshot {
            document,
            inputs,
            revision: change.to_revision,
            render_policy: previous.render_policy,
            assets: Arc::new(assets),
            audio_preparations: Arc::clone(&previous.audio_preparations),
            allow_shaders_next,
        });
        Ok((change, Self::prepare(snapshot, sound)?))
    }

    /// A fresh render validates the candidate before it can inherit cached pictures.
    pub fn finish_picture(
        &self,
        picture: &Frame,
        frame: u32,
        change: &RevisionChange,
        previous: Option<&ComposedFrameCache>,
    ) -> Result<()> {
        ensure!(
            picture.trace.request.timeline_frame == frame
                && picture.trace.revision == self.snapshot.revision,
            "candidate picture does not match the reopened project"
        );
        if let Some(previous) = previous {
            self.transport.inherit_frame_cache(previous, change)?;
        }
        self.snapshot.inputs.check()
    }
}

/// A replacement project on its own transport. Dropping it cancels work and
/// leaves the accepted project, its cursor and its audio untouched.
pub struct PendingReopen {
    prior: Arc<ProjectSnapshot>,
    pub(crate) next: PreparedSnapshot,
    change: RevisionChange,
    cursor: u32,
    picture_size: RenderSize,
    target: RasterTarget,
    wait_for_final: bool,
    result: Option<Result<Frame>>,
}

impl PendingReopen {
    /// Poll without waiting on the render thread. Save failures too, so the
    /// caller can handle them on the same path as a failed input check.
    pub fn is_ready(&mut self) -> bool {
        while self.result.is_none() {
            match self.next.transport.try_next() {
                Ok(None) => return false,
                Ok(Some(picture)) => {
                    let paint = &picture.trace.graphics;
                    if self.wait_for_final
                        && (paint.path_traced_draft > 0 || paint.path_traced_preview > 0)
                    {
                        continue;
                    }
                    self.result = Some(Ok(picture));
                }
                Err(error) => self.result = Some(Err(error)),
            }
        }
        true
    }

    pub(crate) fn wait(mut self) -> Self {
        while !self.is_ready() {
            thread::sleep(Duration::from_millis(1));
        }
        self
    }
}

/// Resources for one accepted revision.
pub struct Viewer {
    pub snapshot: Arc<ProjectSnapshot>,
    pub inspection: Inspection,
    pub controller: Controller,
    pub prepared: PreparedSound,
    // A local player keeps polling after a reload. A remote presenter
    // receives just one parked picture with the new revision.
    progressive: bool,
    audition_output_unavailable: bool,
    strip: Option<Arc<Filmstrip>>,
    clip_thumbnails: Option<Arc<ClipThumbnails>>,
}

enum ThumbnailWorker {
    Filmstrip(Arc<Filmstrip>),
    Placement(String, Arc<ClipThumbnails>),
}

/// The pending request retains its original worker and revision across clean transitions.
/// The sidecar has one such slot. A new request or invalidating edit releases it.
pub struct ThumbnailTicket {
    pub revision: u64,
    sequence: u64,
    worker: ThumbnailWorker,
}

impl ThumbnailTicket {
    pub fn survives(&self, change: &RevisionChange, frame: u32) -> bool {
        matches!(&self.worker, ThumbnailWorker::Placement(path, _) if change.timeline.preserves_thumbnail(path, frame))
    }

    pub fn try_take(&self) -> Result<Option<Thumbnail>> {
        match &self.worker {
            ThumbnailWorker::Filmstrip(worker) => worker.try_take(self.sequence),
            ThumbnailWorker::Placement(_, worker) => worker.try_take(self.sequence),
        }
    }
}

impl Viewer {
    pub fn accepts_media_revision(&self, revision: u64) -> bool {
        self.controller.accepts_media_revision(revision)
    }

    pub(crate) fn accept_metadata(
        &mut self,
        document: crate::project::MarkerDocument,
        inputs: ProjectInputs,
    ) -> Result<RevisionChange> {
        use crate::{OutputDamage, ProjectDamage, TimelineChange};
        let mut change = RevisionChange::after(
            self.snapshot.revision,
            ProjectDamage {
                picture: OutputDamage::None,
                audio: OutputDamage::None,
            },
        )?;
        change.timeline = TimelineChange::Known {
            occurrences: vec![],
            thumbnails: vec![],
        };
        let document = document.into_document();
        let inspection = document.inspection()?;
        inputs.check()?;
        self.controller.advance_metadata(change.to_revision)?;
        self.snapshot = Arc::new(ProjectSnapshot {
            document,
            inputs,
            revision: change.to_revision,
            render_policy: self.snapshot.render_policy,
            assets: Arc::clone(&self.snapshot.assets),
            audio_preparations: Arc::clone(&self.snapshot.audio_preparations),
            allow_shaders_next: Arc::clone(&self.snapshot.allow_shaders_next),
        });
        self.inspection = inspection;
        Ok(change)
    }
    /// The peaks of each sound placement of the accepted revision, by its
    /// address, from 0 to 255 across the frames the placement plays.
    pub fn waveforms(&self) -> std::collections::BTreeMap<&str, &[u8]> {
        fn visit<'a>(
            placements: &'a [crate::inspect::Placement],
            peaks: &'a [Vec<u8>],
            found: &mut std::collections::BTreeMap<&'a str, &'a [u8]>,
        ) {
            for placement in placements {
                if let Some(crate::project_watch::InputOwner::Audio(index)) = placement.owner
                    && let Some(peaks) = peaks.get(index)
                {
                    found.insert(&placement.path, peaks);
                }
                visit(&placement.children, peaks, found);
            }
        }
        let mut found = std::collections::BTreeMap::new();
        visit(
            &self.inspection.placements,
            &self.prepared.waveforms,
            &mut found,
        );
        found
    }

    pub fn open(path: &Path, revision: u64) -> Result<Self> {
        Self::open_with(path, revision, OpenOptions::default())
    }

    pub fn open_with(path: &Path, revision: u64, options: OpenOptions) -> Result<Self> {
        Self::open_with_presentation(path, revision, true, options)
    }

    /// Wait for the remote presenter to supply its first sample and target.
    #[doc(hidden)]
    pub fn open_unpresented(path: &Path, revision: u64) -> Result<Self> {
        Self::open_unpresented_with(path, revision, OpenOptions::default())
    }

    pub fn open_unpresented_with(path: &Path, revision: u64, options: OpenOptions) -> Result<Self> {
        Self::open_with_presentation(path, revision, false, options)
    }

    fn open_with_presentation(
        path: &Path,
        revision: u64,
        present: bool,
        options: OpenOptions,
    ) -> Result<Self> {
        let snapshot = ProjectSnapshot::load_with(path, revision, options)?;
        Self::from_prepared(PreparedSnapshot::prepare(snapshot, None)?, present)
    }

    pub(crate) fn from_prepared(next: PreparedSnapshot, present: bool) -> Result<Self> {
        let mut controller = Controller::new(next.inspection.duration, next.inspection.fps);
        if present {
            controller
                .attach_transport(next.transport)
                .map_err(|error| error.context(next.snapshot.inputs.clone()))?;
        } else {
            controller.bind_transport(next.transport);
        }
        Ok(Self {
            snapshot: next.snapshot,
            inspection: next.inspection,
            prepared: next.sound,
            progressive: present,
            audition_output_unavailable: false,
            controller,
            strip: None,
            clip_thumbnails: None,
        })
    }

    pub fn frame_cache_stats(&self) -> FrameCacheStats {
        self.controller
            .frame_cache()
            .expect("open viewer has a transport")
            .stats()
    }

    /// Get an accepted composed picture for an independent presentation worker.
    #[doc(hidden)]
    pub fn retained_picture(&self, frame: u32, draft: bool) -> Option<Frame> {
        let target = self.controller.picture_target()?.with_draft(draft);
        let mut picture = self.controller.frame_cache()?.get(frame, target)?;
        picture.trace.revision = self.snapshot.revision;
        Some(picture)
    }

    /// Let later presentation requests reuse an independently evaluated picture.
    #[doc(hidden)]
    pub fn retain_picture(&self, picture: &Frame) {
        if picture.trace.revision == self.snapshot.revision
            && let Some(cache) = self.controller.frame_cache()
        {
            cache.retain_picture(
                picture,
                self.controller.picture_target().expect("open transport"),
            );
        }
    }

    #[doc(hidden)]
    pub fn native_picture_only(&self) -> bool {
        self.snapshot.native_picture_only()
    }

    #[doc(hidden)]
    pub fn picture_size(&self) -> RenderSize {
        self.controller.picture_size()
    }

    pub(crate) fn picture_target_generation(&self) -> u64 {
        self.controller.picture_target_generation()
    }

    /// Validate a presentation target without touching playback or moving the cursor.
    pub fn set_picture_size(&mut self, size: RenderSize) -> Result<()> {
        ensure!(
            size == RenderSize::Native || !self.native_picture_only(),
            "a fractional spatial studio viewport supports only native output"
        );
        let target = RasterTarget::resolve(&self.snapshot.document.project, size)?;
        self.controller.set_picture_target(size, target);
        Ok(())
    }

    pub fn audio_preparations(&self) -> u64 {
        self.snapshot.audio_preparations.load(Ordering::Relaxed)
    }

    pub fn check_frame(&self, frame: u32) -> Result<()> {
        ensure!(
            frame < self.inspection.duration,
            "frame {frame} outside project"
        );
        Ok(())
    }

    pub fn reopen(
        &mut self,
        path: &Path,
        desired_frame: Option<u32>,
    ) -> Result<(Frame, RevisionChange)> {
        let pending = self.begin_reopen(path, desired_frame)?;
        self.finish_reopen(pending.wait())
    }

    pub fn begin_reopen(&self, path: &Path, desired_frame: Option<u32>) -> Result<PendingReopen> {
        let (change, next) = PreparedSnapshot::reload(path, &self.snapshot, Some(&self.prepared))?;
        self.begin_candidate(next, change, desired_frame)
    }

    pub(crate) fn begin_candidate(
        &self,
        next: PreparedSnapshot,
        change: RevisionChange,
        desired_frame: Option<u32>,
    ) -> Result<PendingReopen> {
        let cursor = desired_frame
            .or(self.controller.displayed)
            .unwrap_or(self.controller.cursor)
            .min(next.inspection.duration - 1);
        let picture_size = if next.snapshot.native_picture_only() {
            RenderSize::Native
        } else {
            self.picture_size()
        };
        let target = RasterTarget::resolve(&next.snapshot.document.project, picture_size)?;
        next.transport
            .seek_sized(cursor, target, true)
            .with_context(|| next.snapshot.inputs.clone())?;
        Ok(PendingReopen {
            prior: Arc::clone(&self.snapshot),
            next,
            change,
            cursor,
            picture_size,
            target,
            wait_for_final: !self.progressive && Engine::path_trace_unavailable().is_none(),
            result: None,
        })
    }

    /// Commit only a ready replacement. Recheck its inputs just before the swap.
    pub fn finish_reopen(&mut self, pending: PendingReopen) -> Result<(Frame, RevisionChange)> {
        let PendingReopen {
            prior,
            next,
            change,
            cursor,
            picture_size,
            target,
            result,
            ..
        } = pending;
        ensure!(
            Arc::ptr_eq(&prior, &self.snapshot) && change.from_revision == self.snapshot.revision,
            "stale reload"
        );
        let picture = result
            .context("reload is still painting")?
            .with_context(|| next.snapshot.inputs.clone())?;
        next.finish_picture(
            &picture,
            cursor,
            &change,
            self.controller.frame_cache().as_ref(),
        )
        .with_context(|| next.snapshot.inputs.clone())?;
        let sound = if change.damage.audio.is_empty() {
            self.controller.take_sound()
        } else {
            None
        };
        let mut controller = Controller::reopened(
            next.inspection.duration,
            next.inspection.fps,
            cursor,
            next.transport,
            sound,
            &picture,
        );
        controller.set_picture_target(picture_size, target);
        controller.set_loop_playback(self.controller.loop_playback());
        *self = Self {
            controller,
            snapshot: next.snapshot,
            inspection: next.inspection,
            prepared: next.sound,
            progressive: self.progressive,
            audition_output_unavailable: self.audition_output_unavailable,
            strip: None,
            clip_thumbnails: None,
        };
        Ok((picture, change))
    }

    pub(crate) fn request_artwork_preview(
        &self,
        pose: Arc<crate::render::ncf::ArtworkPatch>,
        frame: u32,
        draft: bool,
    ) -> Result<Option<mpsc::Receiver<Result<Frame>>>> {
        self.controller
            .request_artwork_preview(self.snapshot.revision, pose, frame, draft)
    }

    fn ensure_sound(&mut self) -> Result<()> {
        if !self.controller.ready() {
            let sdl = sdl2::init().map_err(anyhow::Error::msg)?;
            let audio = sdl.audio().map_err(anyhow::Error::msg)?;
            self.controller
                .attach_sound(Sound::open(&audio, &self.prepared)?);
        }
        Ok(())
    }

    /// The device is opened on demand. Picture-only requests need no audio output.
    pub fn play(&mut self, frame: u32, drafts: bool) -> Result<()> {
        self.play_in(frame, 0..self.inspection.duration, drafts)
    }

    /// Play within a half-open range of project frames, starting at `frame`. With `drafts`
    /// the pictures may be drafts.
    pub fn play_in(&mut self, frame: u32, range: Range<u32>, drafts: bool) -> Result<()> {
        ensure!(
            range.contains(&frame) && range.end <= self.inspection.duration,
            "frame {frame} is not in a valid project playback range {range:?}"
        );
        if self.audition_output_unavailable {
            self.controller.take_sound();
        }
        self.ensure_sound()?;
        self.audition_output_unavailable = false;
        self.controller.play_in(frame, range, drafts)
    }

    /// Audition the accepted mix while parked, returning false if there is no cue to play.
    pub fn audition(&mut self, frame: u32) -> Result<bool> {
        self.check_frame(frame)?;
        let sample = crate::export::sample_boundary(self.inspection.fps, frame)?;
        if self.controller.wants_play() || !self.prepared.can_audition(sample) {
            return Ok(false);
        }
        ensure!(
            !self.audition_output_unavailable,
            "audio output is unavailable"
        );
        let outcome = self
            .ensure_sound()
            .and_then(|()| self.controller.audition_from(sample));
        self.audition_output_unavailable = outcome.is_err();
        outcome.map(|()| true)
    }

    pub fn stop_audition(&mut self) {
        self.controller.stop_audition();
    }

    pub fn retire_audition(&mut self) {
        self.controller.retire_audition();
    }

    pub fn seek(&mut self, frame: u32) -> Result<()> {
        self.check_frame(frame)?;
        self.controller.seek_exact(frame, false)
    }

    /// Show a frame on the way to another one. Its picture may be a draft.
    pub fn scrub(&mut self, frame: u32) -> Result<()> {
        self.check_frame(frame)?;
        self.controller.seek_exact(frame, true)
    }

    pub fn poll(&mut self) -> Result<Option<Frame>> {
        self.controller.poll()
    }

    pub fn export_mp4(&mut self, path: PathBuf) -> Result<ExportJob> {
        self.export_mp4_with_policy(path, crate::render_policy::RenderPolicy::BestEffort)
    }

    pub fn export_mp4_with_policy(
        &mut self,
        path: PathBuf,
        policy: crate::render_policy::RenderPolicy,
    ) -> Result<ExportJob> {
        self.controller
            .export_mp4(path, self.prepared.mix_path(), policy)
    }

    pub fn request_thumbnail(
        &mut self,
        frame: u32,
        placement: Option<&str>,
    ) -> Result<ThumbnailTicket> {
        self.check_frame(frame)?;
        if let Some(path) = placement {
            let occurrence = self
                .inspection
                .placement(path)
                .context("unknown thumbnail placement")?;
            if self.clip_thumbnails.is_none() {
                self.clip_thumbnails = Some(Arc::new(ClipThumbnails::for_project(
                    self.snapshot.document.project.clone(),
                    &self.inspection.placements,
                    Arc::clone(&self.snapshot.assets),
                    self.snapshot.render_policy,
                )?));
            }
            let worker = self.clip_thumbnails.as_ref().unwrap();
            return Ok(ThumbnailTicket {
                revision: self.snapshot.revision,
                sequence: worker.request_placement(frame, occurrence)?,
                worker: ThumbnailWorker::Placement(path.into(), Arc::clone(worker)),
            });
        }
        if self.strip.is_none() {
            self.strip = Some(Arc::new(self.snapshot.open_filmstrip(120)?));
        }
        let worker = self.strip.as_ref().unwrap();
        Ok(ThumbnailTicket {
            revision: self.snapshot.revision,
            sequence: worker.request(frame),
            worker: ThumbnailWorker::Filmstrip(Arc::clone(worker)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, time::Instant};

    fn await_picture<T>(mut poll: impl FnMut() -> Result<Option<T>>) -> Result<T> {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(picture) = poll()? {
                return Ok(picture);
            }
            ensure!(Instant::now() < deadline, "picture did not complete");
            thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn cold_clip_thumbnail_uses_the_accepted_svg_after_a_rejected_reopen() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let project = temp.path().join("project.nothing");
        let svg = temp.path().join("mark.svg");
        fs::write(
            &project,
            r#"<scene width="32" height="16" frame-rate="24">
                <sequence begin="0f" dur="8f" source-start="0s">
                    <shape><rect anchor-u="0" anchor-v="0" width="32" height="16"/>
                    <fill><paint><image href="mark.svg"/></paint></fill></shape>
                </sequence>
            </scene>"#,
        )?;
        fs::write(
            &svg,
            r##"<svg width="32" height="16"><path d="M0 0 H32 V16 H0 Z" fill="#ff0000"/></svg>"##,
        )?;
        let mut viewer = Viewer::open(&project, 0)?;
        viewer.reopen(&project, Some(0))?;

        fs::write(&svg, "invalid SVG")?;
        let error = viewer
            .reopen(&project, Some(0))
            .err()
            .context("accepted a broken SVG")?;
        assert!(format!("{error:#}").contains("parse SVG XML"));
        let shot = viewer.inspection.placements[0].path.clone();
        let ticket = viewer.request_thumbnail(4, Some(&shot))?;
        let picture = await_picture(|| ticket.try_take())?;
        assert_eq!(ticket.revision, 1);
        assert!(picture.rgba.chunks_exact(4).all(|p| p == [255, 0, 0, 255]));
        Ok(())
    }

    #[test]
    fn rejected_caption_font_reopen_keeps_the_accepted_font_bytes() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let project = temp.path().join("project.nothing");
        let font = temp.path().join("title.ttf");
        let original = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/fonts/NothingGridSans.generated.ttf");
        fs::copy(&original, &font)?;
        fs::write(
            temp.path().join("ncf-fonts.json"),
            r#"[{"family":"Title","weight":400,"path":"title.ttf"}]"#,
        )?;
        fs::write(
            &project,
            r##"<scene width="64" height="32" frame-rate="24" background="#000000FF">
                <sequence begin="4f" dur="4f" source-start="0s">
                    <shape><text font-family="Title" font-size="16" x="2" y="18">Hi</text>
                    <fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape>
                </sequence>
            </scene>"##,
        )?;
        let mut viewer = Viewer::open(&project, 0)?;
        let shot = viewer.inspection.placements[0].path.clone();
        let thumbnail = viewer.request_thumbnail(0, Some(&shot))?;
        let pixels = await_picture(|| thumbnail.try_take())?.rgba;
        assert!(pixels.chunks_exact(4).all(|pixel| pixel == [0, 0, 0, 255]));

        fs::write(&font, "invalid font")?;
        let error = viewer
            .reopen(&project, Some(4))
            .err()
            .context("accepted a broken title font")?;
        assert!(format!("{error:#}").contains("invalid font face"));
        assert_eq!(viewer.snapshot.revision, 0);

        viewer.seek(4)?;
        let picture = await_picture(|| viewer.poll())?;
        assert_eq!(picture.trace.request.timeline_frame, 4);
        assert_eq!(picture.trace.revision, 0);
        assert!(picture.rgba.chunks_exact(4).any(|pixel| pixel[0] > 0));

        fs::copy(original, font)?;
        let (parked, change) = viewer.reopen(&project, Some(0))?;
        assert_eq!(parked.trace.request.timeline_frame, 0);
        assert_eq!(change.to_revision, 1);
        Ok(())
    }

    #[test]
    fn pending_thumbnail_survives_a_clean_reopen_and_expires_on_a_dirty_one() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let project = temp.path();
        let folder = project.to_path_buf();
        fs::create_dir_all(&folder)?;
        fs::write(
            project.join("composition.timeline"),
            "composition fps 24/1 size 32x16\n[0,8) V1 plate.nothing\n[0,8) V2 tag.nothing\n",
        )?;
        let card = folder.join("tag.nothing");
        let plate = folder.join("plate.nothing");
        fs::write(&plate, r##"<scene background="#123456FF"/>"##)?;
        let art = r##"<scene><shape><rect anchor-u="0" anchor-v="0" width="32" height="16"/>
            <fill><paint><solid color="#FF0000FF"/></paint></fill></shape></scene>"##;
        fs::write(&card, art)?;
        let mut viewer = Viewer::open(project, 0)?;
        let pending = viewer.request_thumbnail(3, Some("V2:tag.nothing@0"))?;
        fs::write(&plate, r##"<scene background="#2468AAFF"/>"##)?;
        let (_, first) = viewer.reopen(project, Some(3))?;
        assert!(pending.survives(&first, 3));
        fs::write(&card, format!("<!-- host annotation -->\n{art}\n"))?;
        let (_, second) = viewer.reopen(project, Some(3))?;
        assert!(pending.survives(&second, 3));
        let pixels = await_picture(|| pending.try_take())?.rgba;
        assert_eq!(pending.revision, 0);
        assert_eq!(&pixels[..3], &[255, 0, 0]);
        let another = viewer.request_thumbnail(3, Some("V2:tag.nothing@0"))?;
        fs::write(&card, art.replace("#FF0000FF", "#00FF00FF"))?;
        let (_, dirty) = viewer.reopen(project, Some(3))?;
        assert!(!another.survives(&dirty, 3));
        Ok(())
    }
    /// A viewer of a disc that moves for eight frames.
    fn moving_disc(folder: &Path) -> Result<Viewer> {
        let project = folder.join("disc.nothing");
        fs::write(
            &project,
            r##"<scene width="96" height="64" frame-rate="24" background="#102030FF">
                <sequence begin="0f" dur="8f" source-start="0s">
                    <shape translate-x="40.3" translate-y="31.6"><ellipse rx="20.5" ry="18.5"/>
                    <fill><paint><solid color="#FFC070FF"/></paint></fill>
                    <animate attributeName="translate-x"><key frame="0" value="40.3" ease="linear"/>
                    <key frame="8" value="56.9"/></animate></shape>
                </sequence>
            </scene>"##,
        )?;
        Viewer::open(&project, 0)
    }

    fn shown(frame: &Frame) -> (u32, crate::RenderFidelity, bool) {
        let trace = &frame.trace;
        let number = trace.request.timeline_frame;
        (number, frame.render.fidelity, trace.reused_composite)
    }

    #[test]
    fn a_frame_on_the_way_is_a_draft_and_the_one_that_stays_is_finished() -> Result<()> {
        use crate::RenderFidelity::{Draft, Raster};
        let temp = tempfile::tempdir()?;
        let mut viewer = moving_disc(temp.path())?;
        assert_eq!(shown(&await_picture(|| viewer.poll())?), (0, Raster, false));
        viewer.scrub(3)?;
        let draft = await_picture(|| viewer.poll())?;
        assert_eq!(shown(&draft), (3, Draft, false));
        viewer.scrub(3)?;
        assert_eq!(shown(&await_picture(|| viewer.poll())?), (3, Draft, true));
        viewer.seek(3)?;
        let finished = await_picture(|| viewer.poll())?;
        assert_eq!(shown(&finished), (3, Raster, false));
        assert_ne!(finished.rgba, draft.rgba);
        viewer.scrub(3)?;
        assert_eq!(shown(&await_picture(|| viewer.poll())?), (3, Raster, true));
        Ok(())
    }

    #[test]
    fn a_pointer_that_rests_or_lets_go_gets_the_finished_frame() -> Result<()> {
        use crate::RenderFidelity::{Draft, Raster};
        let temp = tempfile::tempdir()?;
        let mut viewer = moving_disc(temp.path())?;
        await_picture(|| viewer.poll())?;
        let control = &mut viewer.controller;
        let next = |control: &mut Controller| -> Result<_> {
            let picture = await_picture(|| control.poll())?;
            control.receiving(picture.trace.request.timeline_frame);
            Ok(shown(&picture))
        };
        control.begin_drag(2)?;
        assert_eq!(next(control)?, (2, Draft, false));
        let stopped = Instant::now();
        control.drag(3)?;
        assert_eq!(next(control)?, (3, Draft, false));
        control.drag(3)?;
        assert_eq!(next(control)?, (3, Raster, false));
        assert!(stopped.elapsed() >= Duration::from_millis(150));
        // It moves on, and lets go before it rests.
        control.drag(5)?;
        assert_eq!(next(control)?, (5, Draft, false));
        control.park(5)?;
        assert_eq!(next(control)?, (5, Raster, false));
        control.park(5)?;
        assert!(control.poll()?.is_none());
        // What is finished already comes back as it is.
        control.begin_drag(3)?;
        assert_eq!(next(control)?, (3, Raster, true));
        control.park(3)?;
        assert!(!control.seeking());
        Ok(())
    }

    #[test]
    fn scene_draft_checks_inputs_before_publishing_and_inherits_unaffected_frames() -> Result<()> {
        use crate::project::Drafts;
        let temp = tempfile::tempdir()?;
        let folder = temp.path();
        fs::write(
            folder.join("composition.timeline"),
            "composition fps 24/1 size 32x16\n[0,8) V1 plate.nothing\n[0,4) V2 mark.nothing\n",
        )?;
        fs::write(
            folder.join("plate.nothing"),
            r##"<scene background="#000000FF"/>"##,
        )?;
        let mark = folder.join("mark.nothing");
        let original = r##"<scene><shape translate-x="0"><rect anchor-u="0" anchor-v="0" width="8" height="8"/>
            <fill><paint><solid color="#FF0000FF"/></paint></fill></shape></scene>"##;
        fs::write(&mark, original)?;
        let mut viewer = Viewer::open(folder, 0)?;
        let before = await_picture(|| viewer.poll())?;
        viewer.seek(6)?;
        let clean = await_picture(|| viewer.poll())?;

        let draft = Drafts::from([(
            mark.clone(),
            original
                .replace("translate-x=\"0\"", "translate-x=\"12\"")
                .into_bytes()
                .into(),
        )]);
        let prepare = |viewer: &Viewer| {
            let (document, inputs) = ProjectInputs::load_with_drafts(folder, &draft)?;
            PreparedSnapshot::candidate(document, inputs, &viewer.snapshot, Some(&viewer.prepared))
        };
        let (change, next) = prepare(&viewer)?;
        viewer.seek(0)?;
        assert_eq!(await_picture(|| viewer.poll())?.rgba, before.rgba);

        // Even a complete picture cannot commit after an input changes.
        let pending = viewer.begin_candidate(next, change, Some(0))?.wait();
        fs::write(&mark, format!("{original}\n"))?;
        assert!(viewer.finish_reopen(pending).is_err());
        assert_eq!(viewer.snapshot.revision, 0);
        viewer.seek(0)?;
        assert_eq!(await_picture(|| viewer.poll())?.rgba, before.rgba);

        let (change, next) = prepare(&viewer)?;
        let pending = viewer.begin_candidate(next, change, Some(0))?.wait();
        let (committed, _) = viewer.finish_reopen(pending)?;
        assert_eq!(committed.trace.revision, 1);
        assert_ne!(committed.rgba, before.rgba);
        fs::write(&mark, &*draft[&mark])?;
        let mut fresh = Viewer::open(folder, 1)?;
        assert_eq!(await_picture(|| fresh.poll())?.rgba, committed.rgba);
        viewer.seek(6)?;
        let inherited = await_picture(|| viewer.poll())?;
        assert!(inherited.trace.reused_composite);
        assert_eq!(inherited.rgba, clean.rgba);
        Ok(())
    }
}
