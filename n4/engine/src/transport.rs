//! Interactive frame transport. Seeking, pausing and resuming share one engine and media cache.
use crate::export::{ExportFfmpeg, ExportReport, write_mp4_with_progress};
use crate::render_policy::RenderPolicy;
use crate::{
    Engine, Frame, Project, RevisionChange,
    graphics::{PreparedRasterAssets, PreparedTextLayouts},
    render_snapshot::RasterTarget,
};
#[cfg(feature = "host-audio")]
mod artwork;
mod frame_cache;
use anyhow::{Context, Result, ensure};
pub use frame_cache::{ComposedFrameCache, FrameCacheStats};
use std::collections::VecDeque;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::thread::{self, JoinHandle};

/// Two completed pictures can wait for the presentation clock.
/// The producer takes another frame only when there is room for its result.
const LOOKAHEAD: usize = 2;

struct State<T> {
    generation: u64,
    retry_cancelled: Arc<AtomicBool>,
    range: Range<u32>,
    target: RasterTarget,
    ready: VecDeque<Result<T>>,
    preview: Option<T>,
    trace_landing: bool,
    export: Option<ExportWork>,
    export_progress: Option<Arc<ExportProgress>>,
    #[cfg(feature = "host-audio")]
    artwork: Option<artwork::Work>,
    /// A parked frame shown as a Draft whose path-traced Final should follow.
    finish: Option<u32>,
    finishing: bool,
    shutdown: bool,
}

struct Queue<T> {
    state: Mutex<State<T>>,
    changed: Condvar,
    /// With `true`, asks a Final being traced to stop; the request stands until `false`
    /// withdraws it ahead of the next trace.
    interrupt: Mutex<Option<Interrupt>>,
}

type Interrupt = Arc<dyn Fn(bool) + Send + Sync>;

impl<T> Queue<T> {
    fn interrupt(&self, stop: bool) {
        if let Some(interrupt) = &*self.interrupt.lock().unwrap() {
            interrupt(stop);
        }
    }

    fn new(target: RasterTarget) -> Self {
        Self {
            state: Mutex::new(State {
                generation: 0,
                retry_cancelled: Arc::default(),
                range: 0..0,
                target,
                ready: VecDeque::with_capacity(LOOKAHEAD),
                preview: None,
                trace_landing: false,
                export: None,
                export_progress: None,
                #[cfg(feature = "host-audio")]
                artwork: None,
                finish: None,
                finishing: false,
                shutdown: false,
            }),
            changed: Condvar::new(),
            interrupt: Mutex::new(None),
        }
    }

    fn replace(&self, range: Range<u32>, trace_landing: bool, target: RasterTarget) {
        let mut state = self.state.lock().unwrap();
        state.advance_generation();
        state.range = range;
        state.target = target;
        state.ready.clear();
        state.preview = None;
        state.trace_landing = trace_landing;
        state.finish = None;
        if state.finishing {
            self.interrupt(true);
        }
        self.changed.notify_one();
    }

    fn pop(&self) -> Result<Option<T>> {
        let mut state = self.state.lock().unwrap();
        let item = state
            .ready
            .pop_front()
            .or_else(|| state.preview.take().map(Ok));
        if item.is_some() {
            self.changed.notify_one();
        }
        item.transpose()
    }

    // Only move work that has not started. An expensive in-flight picture still
    // gets to the screen, even when the clock advances on every UI poll.
    fn skip_before(&self, due: u32, shot_ends: &[u32]) {
        let mut state = self.state.lock().unwrap();
        if state.range.is_empty() || state.range.start >= due {
            return;
        }
        let next_cut = shot_ends.partition_point(|&cut| cut < state.range.start);
        let first_protected = shot_ends.get(next_cut).copied().unwrap_or(state.range.end);
        state.range.start = due.min(first_protected).min(state.range.end - 1);
    }

    fn run<E>(
        &self,
        engine: &mut E,
        mut render: impl FnMut(&mut E, u32, RasterTarget) -> Result<T>,
        mut export: impl FnMut(&mut E, &ExportWork) -> Result<ExportReport>,
        is_draft: impl Fn(&T) -> bool,
        mut finish: impl FnMut(&mut E, u32, RasterTarget, &mut dyn FnMut(T)) -> Result<T>,
        #[cfg(feature = "host-audio")] mut artwork: impl FnMut(&mut E, artwork::Work),
    ) {
        loop {
            let mut state = self.state.lock().unwrap();
            while !state.shutdown
                && state.export.is_none()
                && state.finish.is_none()
                && state.no_artwork()
                && (state.range.is_empty() || state.ready.len() == LOOKAHEAD)
            {
                state = self.changed.wait(state).unwrap();
            }
            if state.shutdown {
                return;
            }
            #[cfg(feature = "host-audio")]
            if let Some(work) = state.artwork.take() {
                let cancelled = Arc::clone(&state.retry_cancelled);
                drop(state);
                crate::render_runtime::with_retry_cancelled(cancelled, || artwork(engine, work));
                continue;
            }
            // Parked on a Draft with nothing else to do: trace its Final and present it after.
            if state.export.is_none()
                && state.range.is_empty()
                && let Some(frame) = state.finish.take()
            {
                let generation = state.generation;
                let target = state.target;
                let cancelled = Arc::clone(&state.retry_cancelled);
                state.finishing = true;
                // Under the lock, so a request to stop an earlier trace cannot land on this one
                // and one meant for this one cannot be withdrawn.
                self.interrupt(false);
                drop(state);
                let result = crate::render_runtime::with_retry_cancelled(cancelled, || {
                    finish(engine, frame, target, &mut |preview| {
                        let mut state = self.state.lock().unwrap();
                        if state.generation == generation && !state.shutdown && state.no_artwork() {
                            // A slow viewer only needs the latest sample for this seek.
                            state.preview = Some(preview);
                        }
                    })
                });
                let mut state = self.state.lock().unwrap();
                state.finishing = false;
                state.preview = None;
                // Moving on interrupts the trace; its error is not the new request's.
                if state.generation == generation && !state.shutdown {
                    if result.is_err() && !state.no_artwork() {
                        // The preview interrupts a long trace. Preserve the parked request.
                        state.finish = Some(frame);
                    } else {
                        state.ready.push_back(result);
                    }
                }
                continue;
            }
            if let Some(job) = state.export.take() {
                drop(state);
                let result = export(engine, &job);
                self.state.lock().unwrap().export_progress = None;
                let _ = job.result.send(result);
                continue;
            }
            let generation = state.generation;
            let target = state.target;
            let frame = state.range.next().expect("nonempty render range");
            let cancelled = Arc::clone(&state.retry_cancelled);
            drop(state);
            // Decoding, GPU submission, and readback never hold the command mailbox.
            let result = crate::render_runtime::with_retry_cancelled(cancelled, || {
                render(engine, frame, target)
            });
            let mut state = self.state.lock().unwrap();
            if state.generation == generation && !state.shutdown {
                if result.is_err() {
                    state.range = 0..0;
                }
                if state.trace_landing
                    && state.range.is_empty()
                    && result.as_ref().is_ok_and(&is_draft)
                {
                    state.finish = Some(frame);
                }
                state.ready.push_back(result);
            }
        }
    }

    fn stop(&self) {
        let mut state = self.state.lock().unwrap();
        state.shutdown = true;
        state.retry_cancelled.store(true, Ordering::Release);
        if state.finishing {
            self.interrupt(true);
        }
        if let Some(progress) = &state.export_progress {
            progress.cancel();
        }
        state.export = None;
        #[cfg(feature = "host-audio")]
        {
            state.artwork = None;
        }
        self.changed.notify_one();
    }
}

impl<T> State<T> {
    fn advance_generation(&mut self) {
        self.generation += 1;
        self.retry_cancelled.store(true, Ordering::Release);
        self.retry_cancelled = Arc::default();
    }

    #[cfg(feature = "host-audio")]
    fn no_artwork(&self) -> bool {
        self.artwork.is_none()
    }

    #[cfg(not(feature = "host-audio"))]
    fn no_artwork(&self) -> bool {
        true
    }
}

#[derive(Default)]
struct ExportProgress {
    rendered: AtomicU32,
    cancelled: Arc<AtomicBool>,
    /// Reaches a Final the export is tracing, which can take seconds a frame.
    interrupt: Mutex<Option<Interrupt>>,
}

impl ExportProgress {
    fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        if let Some(interrupt) = &*self.interrupt.lock().unwrap() {
            interrupt(true);
        }
    }
}

struct ExportWork {
    policy: RenderPolicy,
    path: PathBuf,
    audio: Option<PathBuf>,
    ffmpeg: ExportFfmpeg,
    progress: Arc<ExportProgress>,
    result: mpsc::SyncSender<Result<ExportReport>>,
}

impl ExportWork {
    fn run(&self, engine: &mut Engine) -> Result<ExportReport> {
        crate::render_runtime::with_retry_cancelled(Arc::clone(&self.progress.cancelled), || {
            self.render(engine)
        })
    }

    fn render(&self, engine: &mut Engine) -> Result<ExportReport> {
        self.checkpoint(0)?;
        let ffmpeg = self
            .ffmpeg
            .executable(|| self.checkpoint(0))
            .map_err(|error| {
                crate::render_policy::into_failure(error, "export_ffmpeg_unavailable", "delivery")
            })?;
        let mut engine = engine.fork_with_policy(self.policy)?;
        let cancel = engine.final_cancel();
        *self.progress.interrupt.lock().unwrap() = Some(Arc::new(move |stop| {
            if stop {
                cancel.cancel()
            }
        }));
        write_mp4_with_progress(
            &mut engine,
            &self.path,
            self.audio.as_deref(),
            ffmpeg,
            |n| self.checkpoint(n),
        )
    }

    fn checkpoint(&self, rendered: u32) -> Result<()> {
        self.progress.rendered.store(rendered, Ordering::Relaxed);
        ensure!(
            !self.progress.cancelled.load(Ordering::Relaxed),
            "export cancelled"
        );
        Ok(())
    }
}

/// One delivery job using the transport's accepted inputs.
pub struct ExportJob {
    progress: Arc<ExportProgress>,
    result: mpsc::Receiver<Result<ExportReport>>,
}

impl ExportJob {
    pub fn rendered(&self) -> u32 {
        self.progress.rendered.load(Ordering::Relaxed)
    }

    pub fn cancellation_requested(&self) -> bool {
        self.progress.cancelled.load(Ordering::Relaxed)
    }

    pub fn cancel(&self) {
        self.progress.cancel();
    }

    pub fn poll(&self) -> Result<Option<ExportReport>> {
        match self.result.try_recv() {
            Ok(result) => result.map(Some),
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            Err(mpsc::TryRecvError::Disconnected) => anyhow::bail!("export worker stopped"),
        }
    }
}

impl Drop for ExportJob {
    fn drop(&mut self) {
        self.cancel();
    }
}

pub struct Transport {
    duration: u32,
    shot_ends: Vec<u32>,
    queue: Arc<Queue<Frame>>,
    cache: ComposedFrameCache,
    native: RasterTarget,
    // Metadata revisions share the worker's render revision and cache.
    presentation_revision: u64,
    thread: Option<JoinHandle<()>>,
}

struct RenderWorker {
    engine: Engine,
    cache: ComposedFrameCache,
}

impl Transport {
    /// Wait for the initial source index and compositor before returning.
    /// Interactive commands reuse this worker for the lifetime of the open project.
    pub fn open(project: Project) -> Result<Self> {
        Self::open_revision(project, 0)
    }

    /// Open a worker on the specified accepted revision.
    pub fn open_revision(project: Project, revision: u64) -> Result<Self> {
        Self::open_with_artwork(project, revision, None, None)
    }

    pub(crate) fn open_with_artwork(
        project: Project,
        revision: u64,
        raster_assets: Option<Arc<PreparedRasterAssets>>,
        text_layouts: Option<Arc<PreparedTextLayouts>>,
    ) -> Result<Self> {
        Self::open_with_artwork_policy(
            project,
            revision,
            raster_assets,
            text_layouts,
            RenderPolicy::BestEffort,
        )
    }

    pub(crate) fn open_with_artwork_policy(
        project: Project,
        revision: u64,
        raster_assets: Option<Arc<PreparedRasterAssets>>,
        text_layouts: Option<Arc<PreparedTextLayouts>>,
        policy: RenderPolicy,
    ) -> Result<Self> {
        let duration = project.duration()?;
        let shot_ends = project
            .shots
            .iter()
            .scan(0, |start, shot| {
                *start += shot.duration;
                Some(*start)
            })
            .collect();
        let native = RasterTarget::native(project.size);
        let queue = Arc::new(Queue::new(native));
        let worker_queue = Arc::clone(&queue);
        let cache = ComposedFrameCache::new(revision);
        let worker_cache = cache.clone();
        let (initialized, opened) = mpsc::sync_channel(1);
        let thread = thread::Builder::new()
            .name("n4-transport".into())
            .spawn(move || {
                let mut engine = match Engine::new_with_artwork_policy(
                    project,
                    raster_assets.as_deref(),
                    text_layouts.as_deref(),
                    policy,
                )
                .and_then(|mut engine| {
                    engine.prepare_session_artwork()?;
                    Ok(engine)
                }) {
                    Ok(engine) => engine,
                    Err(error) => {
                        let _ = initialized.send(Err(error));
                        return;
                    }
                };
                engine.revision = revision;
                worker_cache.select(&engine);
                // Finished path-traced pictures outlive this revision and this process.
                let traces = Engine::path_trace_unavailable().is_none()
                    && engine.persist_finals_in_user_cache().is_ok();
                let cancel = engine.final_cancel();
                *worker_queue.interrupt.lock().unwrap() = Some(Arc::new(move |stop| {
                    if stop {
                        cancel.cancel()
                    } else {
                        cancel.rearm()
                    }
                }));
                if initialized.send(Ok(())).is_ok() {
                    worker_queue.run(
                        &mut RenderWorker {
                            engine,
                            cache: worker_cache,
                        },
                        |worker, frame, target| {
                            worker.cache.render(&mut worker.engine, frame, target)
                        },
                        |worker, job| job.run(&mut worker.engine),
                        |picture: &Frame| traces && picture.trace.graphics.path_traced_draft > 0,
                        |worker, frame, target, preview| {
                            worker
                                .cache
                                .finish(&mut worker.engine, frame, target, preview)
                        },
                        #[cfg(feature = "host-audio")]
                        |worker, work| work.run(worker),
                    );
                }
            })?;
        opened
            .recv()
            .context("transport worker stopped while opening")??;
        Ok(Self {
            duration,
            shot_ends,
            queue,
            cache,
            native,
            presentation_revision: revision,
            thread: Some(thread),
        })
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn native_target(&self) -> RasterTarget {
        self.native
    }

    pub fn frame_cache(&self) -> ComposedFrameCache {
        self.cache.at_revision(self.presentation_revision)
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn advance_metadata(&mut self, revision: u64) {
        self.presentation_revision = revision;
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn accepts_media_revision(&self, revision: u64) -> bool {
        (self.cache.revision()..=self.presentation_revision).contains(&revision)
    }

    /// Carry independently proven clean pictures into a validated candidate.
    pub fn inherit_frame_cache(
        &self,
        previous: &ComposedFrameCache,
        change: &RevisionChange,
    ) -> Result<()> {
        self.cache.inherit(previous, change)
    }

    /// Request exactly one picture. Older queued and in-flight results are discarded.
    pub fn seek(&self, frame: u32) -> Result<()> {
        self.seek_sized(frame, self.native, true)
    }

    pub(crate) fn seek_sized(
        &self,
        frame: u32,
        target: RasterTarget,
        trace_landing: bool,
    ) -> Result<()> {
        self.check_frame(frame)?;
        self.queue.replace(frame..frame + 1, trace_landing, target);
        Ok(())
    }

    /// Return consecutive frames from the specified position to the exclusive project end.
    /// The host schedules presentation against its audio clock.
    pub fn play_from(&self, frame: u32) -> Result<()> {
        self.play_sized(frame, self.native)
    }

    pub(crate) fn play_sized(&self, frame: u32, target: RasterTarget) -> Result<()> {
        self.check_frame(frame)?;
        self.queue.replace(frame..self.duration, false, target);
        Ok(())
    }

    /// Advance pending playback work to the audio clock during overload.
    /// The opening frame of each cut and the final frame remain scheduled.
    pub fn skip_before(&self, due: u32) {
        self.queue.skip_before(due, &self.shot_ends);
    }

    pub fn starts_shot(&self, frame: u32) -> bool {
        frame == 0 || self.shot_ends.binary_search(&frame).is_ok()
    }

    /// The exclusive end of the shot containing this frame.
    pub fn shot_end(&self, frame: u32) -> u32 {
        let i = self.shot_ends.partition_point(|&cut| cut <= frame);
        self.shot_ends.get(i).copied().unwrap_or(self.duration)
    }

    pub fn pause(&self) {
        self.queue.replace(0..0, false, self.native);
    }

    /// Schedule delivery after any picture already in flight. The caller owns
    /// the prepared PCM spool for the lifetime of the job.
    pub fn export_mp4(&self, path: PathBuf, audio: Option<PathBuf>) -> Result<ExportJob> {
        self.export_mp4_with_policy(path, audio, RenderPolicy::BestEffort)
    }

    pub fn export_mp4_with_policy(
        &self,
        path: PathBuf,
        audio: Option<PathBuf>,
        policy: RenderPolicy,
    ) -> Result<ExportJob> {
        self.export_mp4_with_ffmpeg(path, audio, policy, ExportFfmpeg::FromPath)
    }

    pub(crate) fn export_mp4_with_ffmpeg(
        &self,
        path: PathBuf,
        audio: Option<PathBuf>,
        policy: RenderPolicy,
        ffmpeg: ExportFfmpeg,
    ) -> Result<ExportJob> {
        ensure!(
            self.thread
                .as_ref()
                .is_some_and(|thread| !thread.is_finished()),
            "transport worker stopped"
        );
        let mut state = self.queue.state.lock().unwrap();
        ensure!(
            state.export_progress.is_none(),
            "export already in progress"
        );
        ensure!(state.no_artwork(), "artwork edit already queued");
        state.advance_generation();
        state.range = 0..0;
        state.ready.clear();
        state.preview = None;
        state.finish = None;
        // The export does not wait behind a Final traced for a parked frame.
        if state.finishing {
            self.queue.interrupt(true);
        }
        let (result, receive) = mpsc::sync_channel(1);
        let progress = Arc::new(ExportProgress {
            rendered: AtomicU32::new(0),
            cancelled: Arc::default(),
            interrupt: Mutex::new(None),
        });
        state.export_progress = Some(Arc::clone(&progress));
        state.export = Some(ExportWork {
            policy,
            path,
            audio,
            ffmpeg,
            progress: Arc::clone(&progress),
            result,
        });
        self.queue.changed.notify_one();
        Ok(ExportJob {
            progress,
            result: receive,
        })
    }

    /// Poll without waiting for media, GPU work or a free place in the playback queue.
    pub fn try_next(&self) -> Result<Option<Frame>> {
        ensure!(
            self.thread.as_ref().is_some_and(|t| !t.is_finished()),
            "transport worker stopped"
        );
        Ok(self.queue.pop()?.map(|mut picture| {
            picture.trace.revision = self.presentation_revision;
            picture
        }))
    }

    fn check_frame(&self, frame: u32) -> Result<()> {
        ensure!(
            frame < self.duration,
            "frame {frame} outside transport duration {}",
            self.duration
        );
        Ok(())
    }
}

impl Drop for Transport {
    fn drop(&mut self) {
        self.queue.stop();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn next<T>(queue: &Queue<T>) -> Result<T> {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if let Some(item) = queue.pop()? {
                return Ok(item);
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for test picture"
            );
            thread::yield_now();
        }
    }

    #[test]
    fn seek_and_pause_reject_an_in_flight_picture() -> Result<()> {
        let queue = Arc::new(Queue::new(RasterTarget::native([1, 1])));
        let other = Arc::clone(&queue);
        let (started_tx, started) = mpsc::channel();
        let (allow_tx, allow) = mpsc::channel();
        let worker = thread::spawn(move || {
            other.run(
                &mut (),
                |_, n, _| {
                    started_tx.send(n)?;
                    allow.recv_timeout(Duration::from_secs(2))?;
                    Ok(n)
                },
                |_, _| unreachable!(),
                |_| false,
                |_, _, _, _| unreachable!(),
                #[cfg(feature = "host-audio")]
                |_, _| unreachable!(),
            )
        });
        queue.replace(4..20, false, RasterTarget::native([1, 1]));
        assert_eq!(started.recv_timeout(Duration::from_secs(2))?, 4);
        queue.replace(16..17, true, RasterTarget::native([1, 1]));
        queue.replace(12..13, true, RasterTarget::native([1, 1]));
        allow_tx.send(())?;
        assert_eq!(started.recv_timeout(Duration::from_secs(2))?, 12);
        queue.replace(0..0, false, RasterTarget::native([1, 1]));
        allow_tx.send(())?;
        queue.replace(18..20, false, RasterTarget::native([1, 1]));
        assert_eq!(started.recv_timeout(Duration::from_secs(2))?, 18);
        allow_tx.send(())?;
        assert_eq!(next(&queue)?, 18);
        assert_eq!(started.recv_timeout(Duration::from_secs(2))?, 19);
        allow_tx.send(())?;
        assert_eq!(next(&queue)?, 19);
        assert!(queue.pop()?.is_none());
        queue.stop();
        worker.join().unwrap();
        Ok(())
    }

    #[test]
    fn overloaded_playback_keeps_the_inflight_picture_and_recovers_at_the_cut() -> Result<()> {
        let queue = Arc::new(Queue::new(RasterTarget::native([1, 1])));
        let other = Arc::clone(&queue);
        let (started_tx, started) = mpsc::channel();
        let (allow_tx, allow) = mpsc::channel();
        let worker = thread::spawn(move || {
            other.run(
                &mut (),
                |_, n, _| {
                    started_tx.send(n)?;
                    allow.recv_timeout(Duration::from_secs(2))?;
                    Ok(n)
                },
                |_, _| unreachable!(),
                |_| false,
                |_, _, _, _| unreachable!(),
                #[cfg(feature = "host-audio")]
                |_, _| unreachable!(),
            )
        });
        let cuts = [12, 18, 24];
        queue.replace(0..24, false, RasterTarget::native([1, 1]));
        let mut pending = 0;
        assert_eq!(started.recv_timeout(Duration::from_secs(2))?, pending);
        // Audio advances while two expensive pictures are already rendering.
        // Crossing the cut still schedules its opening picture. The fast final
        // shot can then play at cadence, all the way to its exact last frame.
        for (due, expected_next) in [
            (0, 1),
            (9, 9),
            (17, 12),
            (19, 18),
            (19, 19),
            (20, 20),
            (21, 21),
            (22, 22),
            (25, 23),
        ] {
            queue.skip_before(due, &cuts);
            allow_tx.send(())?;
            assert_eq!(next(&queue)?, pending);
            pending = started.recv_timeout(Duration::from_secs(2))?;
            assert_eq!(pending, expected_next);
        }
        allow_tx.send(())?;
        assert_eq!(next(&queue)?, 23);
        queue.stop();
        worker.join().unwrap();
        Ok(())
    }

    #[test]
    fn paused_buffer_is_flushed_and_errors_allow_a_new_seek() -> Result<()> {
        let queue = Arc::new(Queue::new(RasterTarget::native([1, 1])));
        let other = Arc::clone(&queue);
        let (started_tx, started) = mpsc::channel();
        let worker = thread::spawn(move || {
            other.run(
                &mut (),
                |_, n, _| {
                    started_tx.send(n)?;
                    ensure!(n != 7, "failed to render test picture");
                    Ok(n)
                },
                |_, _| unreachable!(),
                |_| false,
                |_, _, _, _| unreachable!(),
                #[cfg(feature = "host-audio")]
                |_, _| unreachable!(),
            )
        });
        queue.replace(0..9, false, RasterTarget::native([1, 1]));
        assert_eq!(started.recv_timeout(Duration::from_secs(2))?, 0);
        assert_eq!(started.recv_timeout(Duration::from_secs(2))?, 1);
        assert!(started.recv_timeout(Duration::from_millis(20)).is_err());
        queue.replace(0..0, false, RasterTarget::native([1, 1]));
        assert!(queue.pop()?.is_none());
        queue.replace(6..10, false, RasterTarget::native([1, 1]));
        assert_eq!(next(&queue)?, 6);
        assert!(next(&queue).is_err());
        queue.replace(9..10, true, RasterTarget::native([1, 1]));
        assert_eq!(next(&queue)?, 9);
        queue.stop();
        worker.join().unwrap();
        Ok(())
    }

    #[test]
    fn a_parked_draft_is_followed_by_its_final_unless_the_user_moves_on() -> Result<()> {
        let queue = Arc::new(Queue::new(RasterTarget::native([1, 1])));
        let other = Arc::clone(&queue);
        let (finishing_tx, finishing) = mpsc::channel();
        let (allow_tx, allow) = mpsc::channel::<bool>();
        let interrupted = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&interrupted);
        let interrupt_allow = allow_tx.clone();
        let interrupt_allow = Mutex::new(interrupt_allow);
        *queue.interrupt.lock().unwrap() = Some(Arc::new(move |stop| {
            // The worker withdraws a stale request before each trace; only a stop counts.
            if stop {
                flag.store(true, Ordering::Relaxed);
                let _ = interrupt_allow.lock().unwrap().send(false);
            }
        }));
        let worker = thread::spawn(move || {
            other.run(
                &mut (),
                |_, n, _| Ok(n),
                |_, _| unreachable!(),
                // Odd frames stand for path-traced scenes without a Final.
                |n: &u32| n % 2 == 1,
                |_, n, _, publish| {
                    publish(n + 20);
                    publish(n + 40);
                    finishing_tx.send(n)?;
                    let finished = allow.recv_timeout(Duration::from_secs(2))?;
                    if !finished {
                        publish(n + 60);
                    }
                    ensure!(finished, "render cancelled");
                    Ok(n + 100)
                },
                #[cfg(feature = "host-audio")]
                |_, _| unreachable!(),
            )
        });
        let next = |queue: &Queue<u32>| -> Result<u32> {
            for _ in 0..200 {
                if let Some(n) = queue.pop()? {
                    return Ok(n);
                }
                thread::sleep(Duration::from_millis(5));
            }
            anyhow::bail!("no picture arrived")
        };
        // Parked on a Draft: the Draft arrives at once, the Final after its trace.
        queue.replace(5..6, true, RasterTarget::native([1, 1]));
        assert_eq!(next(&queue)?, 5);
        assert_eq!(finishing.recv_timeout(Duration::from_secs(2))?, 5);
        assert_eq!(next(&queue)?, 45);
        assert!(queue.pop()?.is_none());
        allow_tx.send(true)?;
        assert_eq!(next(&queue)?, 105);
        // An even frame needs no Final, and a Draft passed during playback does not start one.
        queue.replace(6..7, true, RasterTarget::native([1, 1]));
        assert_eq!(next(&queue)?, 6);
        queue.replace(1..3, false, RasterTarget::native([1, 1]));
        assert_eq!((next(&queue)?, next(&queue)?), (1, 2));
        queue.replace(3..4, false, RasterTarget::native([1, 1]));
        assert_eq!(next(&queue)?, 3);
        assert!(finishing.recv_timeout(Duration::from_millis(100)).is_err());
        // Moving on while a Final is traced interrupts it and discards its result.
        queue.replace(7..8, true, RasterTarget::native([1, 1]));
        assert_eq!(next(&queue)?, 7);
        assert_eq!(finishing.recv_timeout(Duration::from_secs(2))?, 7);
        queue.replace(8..9, true, RasterTarget::native([1, 1]));
        assert!(interrupted.load(Ordering::Relaxed));
        assert_eq!(next(&queue)?, 8);
        queue.stop();
        worker.join().unwrap();
        Ok(())
    }
}
