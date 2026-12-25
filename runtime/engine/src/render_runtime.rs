//! Bounded, asynchronous picture requests over immutable render snapshots.
use crate::{
    Engine, Frame, FrameRate, Project, render_policy::RenderPolicy, render_snapshot::SourceSnapshot,
};
use anyhow::{Result, anyhow, ensure};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fmt,
    path::Path,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread::{self, JoinHandle},
};

pub use crate::render_snapshot::{SampleTime, SnapshotSource as RenderSource};
pub use nothing_format::ncf::ExactTime;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum RenderBackend {
    #[default]
    Auto,
    Metal,
}

/// What paints artwork. There is one painter, and it works on the graphics card.
/// A receipt still names it, because clients of earlier releases ask for it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RenderPainter {
    #[default]
    Gpu,
}

/// Deliver the native raster dimensions or fit the authored viewport within pixel bounds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RenderSize {
    Native,
    Fit([u32; 2]),
}

impl From<[u32; 2]> for RenderSize {
    fn from(bounds: [u32; 2]) -> Self {
        Self::Fit(bounds)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SessionId(u64);

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct RequestId(u64);

/// Identity of one captured source. Recapturing a source gives it a distinct identity.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SnapshotId {
    pub session: SessionId,
    /// Revision label supplied by the caller or taken from an accepted host snapshot.
    pub revision: u64,
    source: u64,
}

#[derive(Clone)]
pub struct RenderSnapshot {
    id: SnapshotId,
    source: Arc<SourceSnapshot>,
}

impl RenderSnapshot {
    pub fn id(&self) -> SnapshotId {
        self.id
    }

    pub fn frame_rate(&self) -> FrameRate {
        self.source.frame_rate()
    }

    /// Number of native frame boundaries before the exclusive end of the snapshot.
    pub fn frame_count(&self) -> Result<u32> {
        self.source.frame_count()
    }
}

#[derive(Debug)]
pub enum AdmissionError {
    AtCapacity,
    Closed,
    Invalid(anyhow::Error),
}

impl fmt::Display for AdmissionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AtCapacity => f.write_str("render capacity exhausted"),
            Self::Closed => f.write_str("render session or stream is closed"),
            Self::Invalid(error) => write!(f, "invalid render request: {error:#}"),
        }
    }
}

impl std::error::Error for AdmissionError {}

pub enum RenderOutcome {
    Picture(Frame),
    Failed(anyhow::Error),
    Cancelled,
}

pub struct RenderCompletion {
    pub request: RequestId,
    pub snapshot: SnapshotId,
    pub outcome: RenderOutcome,
    pub adapter: Option<String>,
}

/// Owns the worker and the admission budget shared by its sessions.
pub struct RenderInstance {
    shared: Arc<Shared>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

/// Scope for one project's captures, revisions, and request streams.
/// Callers select the project when capturing a source.
pub struct RenderSession {
    shared: Arc<Shared>,
    id: SessionId,
}

/// Latest-only delivery within this stream. Each accepted replacement settles older requests.
/// Only a stream can ask for drafts. What a session submits is always finished.
pub struct RenderStream {
    shared: Arc<Shared>,
    session: SessionId,
    id: u64,
}

/// Owns the right to take one completion. Dropping it releases interest in the request.
pub struct RenderRequest {
    shared: Arc<Shared>,
    id: RequestId,
    taken: bool,
}

// Keep a viewer and a background render warm without retaining a device per open session.
const PREPARED_LIMIT: usize = 2;

type Prepared = VecDeque<(SnapshotId, Engine)>;
type PictureJob = Box<dyn FnOnce(&mut Prepared) -> Result<(Frame, String)> + Send>;

struct Job {
    id: RequestId,
    picture: PictureJob,
    cancelled: Arc<AtomicBool>,
}

struct RequestState {
    snapshot: SnapshotId,
    stream: Option<u64>,
    running: bool,
    delivered: bool,
    completion: Option<RenderCompletion>,
    cancelled: Arc<AtomicBool>,
}

impl RequestState {
    fn complete(&mut self, request: RequestId, outcome: RenderOutcome, adapter: Option<String>) {
        if matches!(outcome, RenderOutcome::Cancelled) {
            self.cancelled.store(true, Ordering::Release);
        }
        self.completion = Some(RenderCompletion {
            request,
            snapshot: self.snapshot,
            outcome,
            adapter,
        });
    }

    fn settled(&self) -> bool {
        self.delivered || self.completion.is_some()
    }
}

#[derive(Default)]
struct State {
    closed: bool,
    sessions: HashSet<SessionId>,
    streams: HashMap<u64, SessionId>,
    requests: HashMap<RequestId, RequestState>,
    interactive: VecDeque<Job>,
    exact: VecDeque<Job>,
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    capacity: usize,
    backend: RenderBackend,
    policy: RenderPolicy,
}

fn next_id() -> u64 {
    static NEXT_ID: AtomicU64 = AtomicU64::new(1);
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

impl RenderInstance {
    /// The positive capacity includes queued work, running work, and outcomes waiting
    /// for their handles to take them. Each accepted request occupies one slot.
    pub fn new(backend: RenderBackend, capacity: usize) -> Result<Self> {
        Self::new_with_policy(backend, capacity, RenderPolicy::default())
    }

    pub fn new_with_policy(
        backend: RenderBackend,
        capacity: usize,
        policy: RenderPolicy,
    ) -> Result<Self> {
        ensure!(capacity > 0, "render capacity must be positive");
        ensure!(
            backend != RenderBackend::Metal || cfg!(target_os = "macos"),
            "Metal render backend is unavailable on this platform"
        );
        let shared = Arc::new(Shared {
            state: Mutex::new(State::default()),
            changed: Condvar::new(),
            capacity,
            backend,
            policy,
        });
        let worker = {
            let shared = Arc::clone(&shared);
            thread::Builder::new()
                .name("render-worker".into())
                .spawn(move || run_worker(&shared))?
        };
        Ok(Self {
            shared,
            worker: Mutex::new(Some(worker)),
        })
    }

    pub fn open_session(&self) -> Result<RenderSession> {
        let mut state = self.shared.state.lock().unwrap();
        ensure!(!state.closed, "render instance is closed");
        let id = SessionId(next_id());
        state.sessions.insert(id);
        Ok(RenderSession {
            shared: Arc::clone(&self.shared),
            id,
        })
    }

    /// Settle requests and wait for any evaluator call already in progress to release its resources.
    pub fn close(&self) {
        {
            let mut state = self.shared.state.lock().unwrap();
            state.closed = true;
            state.sessions.clear();
            state.streams.clear();
            state.cancel_where(|_| true);
            self.shared.changed.notify_all();
        }
        if let Some(worker) = self.worker.lock().unwrap().take() {
            let _ = worker.join();
        }
    }
}

impl Drop for RenderInstance {
    fn drop(&mut self) {
        self.close();
    }
}

impl RenderSession {
    pub fn id(&self) -> SessionId {
        self.id
    }

    /// `allow_shaders` is whether the shaders of that project may run.
    pub fn open_snapshot(
        &self,
        path: &Path,
        revision: u64,
        source: RenderSource,
        allow_shaders: bool,
    ) -> Result<RenderSnapshot> {
        self.capture(revision, || {
            let snapshot = SourceSnapshot::open(path, &source)?;
            Ok(snapshot.with_shaders(allow_shaders))
        })
    }

    pub fn snapshot(
        &self,
        project: &Project,
        revision: u64,
        source: RenderSource,
    ) -> Result<RenderSnapshot> {
        self.capture(revision, || SourceSnapshot::capture(project, &source))
    }

    #[cfg(feature = "host-audio")]
    pub fn snapshot_project(
        &self,
        snapshot: &crate::host::ProjectSnapshot,
        source: RenderSource,
    ) -> Result<RenderSnapshot> {
        self.capture(snapshot.revision, || {
            SourceSnapshot::capture_project(snapshot, &source)
        })
    }

    fn capture(
        &self,
        revision: u64,
        prepare: impl FnOnce() -> Result<SourceSnapshot>,
    ) -> Result<RenderSnapshot> {
        self.ensure_open()?;
        let source = Arc::new(prepare().map_err(|error| {
            crate::render_policy::into_failure(error, "render_source_open_failed", "capture")
        })?);
        self.ensure_open()?;
        Ok(RenderSnapshot {
            id: SnapshotId {
                session: self.id,
                revision,
                source: next_id(),
            },
            source,
        })
    }

    fn ensure_open(&self) -> Result<()> {
        ensure!(
            self.shared
                .state
                .lock()
                .unwrap()
                .sessions
                .contains(&self.id),
            "render session is closed"
        );
        Ok(())
    }

    pub fn open_stream(&self) -> Result<RenderStream> {
        let mut state = self.shared.state.lock().unwrap();
        ensure!(
            state.sessions.contains(&self.id),
            "render session is closed"
        );
        let id = next_id();
        state.streams.insert(id, self.id);
        Ok(RenderStream {
            shared: Arc::clone(&self.shared),
            session: self.id,
            id,
        })
    }

    pub fn submit(
        &self,
        snapshot: &RenderSnapshot,
        sample: SampleTime,
        size: impl Into<RenderSize>,
    ) -> Result<RenderRequest, AdmissionError> {
        let size = size.into();
        self.shared
            .submit(self.id, None, snapshot, sample, size, false)
    }

    pub fn close(&self) {
        let mut state = self.shared.state.lock().unwrap();
        state.sessions.remove(&self.id);
        state.streams.retain(|_, session| *session != self.id);
        state.cancel_where(|request| request.snapshot.session == self.id);
        self.shared.changed.notify_all();
    }
}

impl Drop for RenderSession {
    fn drop(&mut self) {
        self.close();
    }
}

impl RenderStream {
    pub fn submit(
        &self,
        snapshot: &RenderSnapshot,
        sample: SampleTime,
        size: impl Into<RenderSize>,
    ) -> Result<RenderRequest, AdmissionError> {
        self.replace(snapshot, sample, size.into(), false)
    }

    /// Ask for a picture on the way to another one. It may be a draft, and its
    /// fidelity says so if it is one.
    pub fn submit_draft(
        &self,
        snapshot: &RenderSnapshot,
        sample: SampleTime,
        size: impl Into<RenderSize>,
    ) -> Result<RenderRequest, AdmissionError> {
        self.replace(snapshot, sample, size.into(), true)
    }

    fn replace(
        &self,
        snapshot: &RenderSnapshot,
        sample: SampleTime,
        size: RenderSize,
        draft: bool,
    ) -> Result<RenderRequest, AdmissionError> {
        let stream = Some(self.id);
        self.shared
            .submit(self.session, stream, snapshot, sample, size, draft)
    }

    pub fn close(&self) {
        let mut state = self.shared.state.lock().unwrap();
        state.streams.remove(&self.id);
        state.cancel_where(|request| request.stream == Some(self.id));
        self.shared.changed.notify_all();
    }
}

impl Drop for RenderStream {
    fn drop(&mut self) {
        self.close();
    }
}

impl RenderRequest {
    pub fn id(&self) -> RequestId {
        self.id
    }

    /// Returns true if cancellation won the race against publication.
    pub fn cancel(&self) -> bool {
        let mut state = self.shared.state.lock().unwrap();
        let Some(request) = state.requests.get_mut(&self.id) else {
            return false;
        };
        if request.settled() {
            return false;
        }
        request.complete(self.id, RenderOutcome::Cancelled, None);
        state.remove_settled_jobs();
        self.shared.changed.notify_all();
        true
    }

    /// Wait for this request's outcome.
    ///
    /// # Panics
    ///
    /// Panics if a previous call to [Self::try_take] already delivered the outcome.
    pub fn wait(mut self) -> RenderCompletion {
        assert!(!self.taken, "render completion was already taken");
        let mut state = self.shared.state.lock().unwrap();
        loop {
            if let Some(completion) = state.take(self.id) {
                self.taken = true;
                return completion;
            }
            state = self.shared.changed.wait(state).unwrap();
        }
    }

    pub fn try_take(&mut self) -> Option<RenderCompletion> {
        if self.taken {
            return None;
        }
        let completion = self.shared.state.lock().unwrap().take(self.id)?;
        self.taken = true;
        Some(completion)
    }
}

impl Drop for RenderRequest {
    fn drop(&mut self) {
        if self.taken {
            return;
        }
        let mut state = self.shared.state.lock().unwrap();
        if let Some(request) = state.requests.get_mut(&self.id) {
            request.delivered = true;
            request.completion = None;
            let running = request.running;
            state.remove_settled_jobs();
            if !running {
                state.requests.remove(&self.id);
            }
        }
    }
}

impl State {
    fn cancel_where(&mut self, mut matches: impl FnMut(&RequestState) -> bool) {
        for (&id, request) in &mut self.requests {
            if !request.settled() && matches(request) {
                request.complete(id, RenderOutcome::Cancelled, None);
            }
        }
        self.remove_settled_jobs();
    }

    fn remove_settled_jobs(&mut self) {
        let pending = |job: &Job| !self.requests[&job.id].settled();
        self.interactive.retain(pending);
        self.exact.retain(pending);
    }

    fn pop_job(&mut self, prefer_stream: &mut bool) -> Option<Job> {
        let order = if *prefer_stream {
            [&mut self.interactive, &mut self.exact]
        } else {
            [&mut self.exact, &mut self.interactive]
        };
        let job = order.into_iter().find_map(VecDeque::pop_front)?;
        let request = self.requests.get_mut(&job.id).unwrap();
        request.running = true;
        // Each class gets the next dispatch after the other class runs.
        *prefer_stream = request.stream.is_none();
        Some(job)
    }

    fn take(&mut self, id: RequestId) -> Option<RenderCompletion> {
        let request = self.requests.get_mut(&id)?;
        let completion = request.completion.take()?;
        request.delivered = true;
        if !request.running {
            self.requests.remove(&id);
        }
        Some(completion)
    }
}

impl Shared {
    fn submit(
        self: &Arc<Self>,
        session: SessionId,
        stream: Option<u64>,
        snapshot: &RenderSnapshot,
        sample: SampleTime,
        size: RenderSize,
        draft: bool,
    ) -> Result<RenderRequest, AdmissionError> {
        if snapshot.id.session != session {
            return Err(AdmissionError::Invalid(anyhow!(
                "render snapshot belongs to another session"
            )));
        }
        let plan = snapshot
            .source
            .validate_sample(&sample, size, draft)
            .map_err(AdmissionError::Invalid)?;
        let source = Arc::clone(&snapshot.source);
        let backend = self.backend;
        let policy = self.policy;
        let id = snapshot.id;
        self.admit(
            id,
            stream,
            Box::new(move |prepared| {
                let position = prepared.iter().position(|(cached, _)| *cached == id);
                let entry = if let Some(position) = position {
                    prepared.remove(position).unwrap()
                } else {
                    prepared.retain(|(cached, _)| {
                        cached.session != id.session || cached.revision == id.revision
                    });
                    if prepared.len() == PREPARED_LIMIT {
                        prepared.pop_back();
                    }
                    let mut evaluator = source.prepare_with_policy(backend, policy)?;
                    evaluator.revision = id.revision;
                    (id, evaluator)
                };
                let (id, mut evaluator) = entry;
                let result = source.render_prepared(&mut evaluator, plan);
                if result.is_ok() {
                    prepared.push_front((id, evaluator));
                }
                result
            }),
        )
    }

    fn admit(
        self: &Arc<Self>,
        snapshot: SnapshotId,
        stream: Option<u64>,
        picture: PictureJob,
    ) -> Result<RenderRequest, AdmissionError> {
        let mut state = self.state.lock().unwrap();
        if !state.sessions.contains(&snapshot.session)
            || stream.is_some_and(|id| state.streams.get(&id) != Some(&snapshot.session))
        {
            return Err(AdmissionError::Closed);
        }
        if state.requests.len() >= self.capacity {
            return Err(AdmissionError::AtCapacity);
        }
        let id = RequestId(next_id());
        if let Some(stream) = stream {
            state.cancel_where(|request| request.stream == Some(stream));
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        state.requests.insert(
            id,
            RequestState {
                snapshot,
                stream,
                running: false,
                delivered: false,
                completion: None,
                cancelled: Arc::clone(&cancelled),
            },
        );
        let job = Job {
            id,
            picture,
            cancelled,
        };
        if stream.is_some() {
            state.interactive.push_back(job);
        } else {
            state.exact.push_back(job);
        }
        self.changed.notify_all();
        Ok(RenderRequest {
            shared: Arc::clone(self),
            id,
            taken: false,
        })
    }
}

thread_local! {
    static RUNNING_CANCELLED: std::cell::RefCell<Option<Arc<AtomicBool>>> = const { std::cell::RefCell::new(None) };
}

pub(crate) fn retry_cancelled() -> bool {
    RUNNING_CANCELLED.with_borrow(|flag| {
        flag.as_ref()
            .is_some_and(|flag| flag.load(Ordering::Acquire))
    })
}

pub(crate) fn with_retry_cancelled<T>(cancelled: Arc<AtomicBool>, work: impl FnOnce() -> T) -> T {
    struct Restore(Option<Arc<AtomicBool>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            RUNNING_CANCELLED.set(self.0.take());
        }
    }
    let _restore = Restore(RUNNING_CANCELLED.replace(Some(cancelled)));
    work()
}

fn run_worker(shared: &Shared) {
    let mut prepared = Prepared::new();
    let mut prefer_stream = true;
    loop {
        let job = {
            let mut state = shared.state.lock().unwrap();
            loop {
                if state.closed {
                    return;
                }
                if let Some(position) = prepared
                    .iter()
                    .position(|(cached, _)| !state.sessions.contains(&cached.session))
                {
                    // Release GPU resources outside the admission lock, including while idle.
                    let expired = prepared.remove(position);
                    drop(state);
                    drop(expired);
                    state = shared.state.lock().unwrap();
                    continue;
                }
                if let Some(job) = state.pop_job(&mut prefer_stream) {
                    break job;
                }
                state = shared.changed.wait(state).unwrap();
            }
        };
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            with_retry_cancelled(job.cancelled, || (job.picture)(&mut prepared))
        }))
        .unwrap_or_else(|_| {
            prepared.clear();
            Err(crate::render_policy::into_failure(
                anyhow!("render evaluator panicked"),
                "render_panicked",
                "render",
            ))
        });
        let mut state = shared.state.lock().unwrap();
        let request = state.requests.get_mut(&job.id).unwrap();
        request.running = false;
        if request.delivered {
            state.requests.remove(&job.id);
        } else if !request.settled() {
            let (outcome, adapter) = match result {
                Ok((frame, adapter)) => (RenderOutcome::Picture(frame), Some(adapter)),
                Err(error) => (RenderOutcome::Failed(error), None),
            };
            request.complete(job.id, outcome, adapter);
        }
        shared.changed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::mpsc, time::Duration};

    fn snapshot(session: &RenderSession) -> SnapshotId {
        SnapshotId {
            session: session.id(),
            revision: 7,
            source: next_id(),
        }
    }

    fn fail() -> PictureJob {
        Box::new(|_| Err(anyhow!("evaluator returned a diagnostic")))
    }

    fn blocked() -> (PictureJob, mpsc::Receiver<()>, mpsc::Sender<()>) {
        let (started, entered) = mpsc::channel();
        let (release, resume) = mpsc::channel();
        let job = Box::new(move |_: &mut Prepared| {
            started.send(())?;
            resume.recv_timeout(Duration::from_secs(5))?;
            Err(anyhow!("blocked evaluator finished"))
        });
        (job, entered, release)
    }

    fn wait_for_publication(request: &RenderRequest) {
        let state = request.shared.state.lock().unwrap();
        let (_state, timeout) = request
            .shared
            .changed
            .wait_timeout_while(state, Duration::from_secs(5), |state| {
                !state.requests[&request.id()].settled()
            })
            .unwrap();
        assert!(!timeout.timed_out(), "request did not publish an outcome");
    }

    #[test]
    fn running_and_undelivered_requests_exhaust_capacity() -> Result<()> {
        let instance = RenderInstance::new(RenderBackend::Auto, 2)?;
        let session = instance.open_session()?;
        let id = snapshot(&session);
        let (job, entered, release) = blocked();
        let running = instance.shared.admit(id, None, job)?;
        entered.recv_timeout(Duration::from_secs(5))?;
        let queued = instance.shared.admit(id, None, fail())?;
        assert!(matches!(
            instance.shared.admit(id, None, fail()),
            Err(AdmissionError::AtCapacity)
        ));
        assert!(running.cancel());
        assert!(!running.cancel());
        assert!(matches!(running.wait().outcome, RenderOutcome::Cancelled));
        assert!(matches!(
            instance.shared.admit(id, None, fail()),
            Err(AdmissionError::AtCapacity)
        ));
        release.send(())?;
        wait_for_publication(&queued);
        // The prior worker slot is free, but the undelivered outcome keeps its slot.
        let mut retry = instance.shared.admit(id, None, fail())?;
        wait_for_publication(&retry);
        assert!(!queued.cancel());
        assert!(!retry.cancel());
        assert!(matches!(
            instance.shared.admit(id, None, fail()),
            Err(AdmissionError::AtCapacity)
        ));
        let delivery = retry.try_take().unwrap();
        assert_eq!(delivery.request, retry.id());
        assert_eq!(delivery.snapshot, id);
        assert!(matches!(delivery.outcome, RenderOutcome::Failed(_)));
        assert!(retry.try_take().is_none());
        assert!(matches!(queued.wait().outcome, RenderOutcome::Failed(_)));
        Ok(())
    }

    #[test]
    fn replacement_is_local_and_refusal_keeps_the_previous_request() -> Result<()> {
        let instance = RenderInstance::new(RenderBackend::Auto, 4)?;
        let session = instance.open_session()?;
        let a = session.open_stream()?;
        let b = session.open_stream()?;
        let id = snapshot(&session);
        let (job, entered, release) = blocked();
        let running = instance.shared.admit(id, Some(a.id), job)?;
        entered.recv_timeout(Duration::from_secs(5))?;
        let exact = instance.shared.admit(id, None, fail())?;
        let a_first = instance.shared.admit(id, Some(a.id), fail())?;
        assert!(matches!(running.wait().outcome, RenderOutcome::Cancelled));
        let mut b_first = instance.shared.admit(id, Some(b.id), fail())?;
        assert!(matches!(
            instance.shared.admit(id, Some(a.id), fail()),
            Err(AdmissionError::AtCapacity)
        ));
        let mut a_first = a_first;
        assert!(a_first.try_take().is_none());
        drop(exact);
        let a_next = instance.shared.admit(id, Some(a.id), fail())?;
        assert!(matches!(a_first.wait().outcome, RenderOutcome::Cancelled));
        assert!(b_first.try_take().is_none());
        a.close();
        assert!(matches!(a_next.wait().outcome, RenderOutcome::Cancelled));
        release.send(())?;
        assert!(matches!(b_first.wait().outcome, RenderOutcome::Failed(_)));
        Ok(())
    }

    #[test]
    fn closing_cancels_running_and_queued_work_without_affecting_siblings() -> Result<()> {
        let first = RenderInstance::new(RenderBackend::Auto, 3)?;
        let second = RenderInstance::new(RenderBackend::Auto, 1)?;
        let a = first.open_session()?;
        let b = first.open_session()?;
        let c = second.open_session()?;
        let a_snapshot = snapshot(&a);
        let b_snapshot = snapshot(&b);
        let c_snapshot = snapshot(&c);
        assert_eq!(a_snapshot.revision, b_snapshot.revision);
        assert_ne!(a_snapshot.session, b_snapshot.session);
        assert_ne!(b_snapshot.session, c_snapshot.session);

        let (job, entered, release) = blocked();
        let running = first.shared.admit(a_snapshot, None, job)?;
        entered.recv_timeout(Duration::from_secs(5))?;
        let queued = first.shared.admit(a_snapshot, None, fail())?;
        let sibling = first.shared.admit(b_snapshot, None, fail())?;
        let other_instance = second.shared.admit(c_snapshot, None, fail())?;
        a.close();
        assert!(a.open_stream().is_err());
        assert!(matches!(
            first.shared.admit(a_snapshot, None, fail()),
            Err(AdmissionError::Closed)
        ));
        assert!(matches!(queued.wait().outcome, RenderOutcome::Cancelled));
        assert!(matches!(running.wait().outcome, RenderOutcome::Cancelled));

        let other = other_instance.wait();
        assert_eq!(other.snapshot, c_snapshot);
        assert!(matches!(other.outcome, RenderOutcome::Failed(_)));
        release.send(())?;
        let survives = sibling.wait();
        assert_eq!(survives.snapshot, b_snapshot);
        assert!(matches!(survives.outcome, RenderOutcome::Failed(_)));
        first.close();
        assert!(first.open_session().is_err());
        assert!(second.open_session().is_ok());
        Ok(())
    }

    #[test]
    fn interactive_dispatch_has_priority_after_batch_without_starving_exact() -> Result<()> {
        let instance = RenderInstance::new(RenderBackend::Auto, 4)?;
        let session = instance.open_session()?;
        let a = session.open_stream()?;
        let b = session.open_stream()?;
        let id = snapshot(&session);
        let (job, entered, release) = blocked();
        let running = instance.shared.admit(id, None, job)?;
        entered.recv_timeout(Duration::from_secs(5))?;

        let (record, started) = mpsc::channel();
        let job = |name| {
            let record = record.clone();
            Box::new(move |_: &mut Prepared| {
                record.send(name)?;
                Err(anyhow!("evaluator returned a diagnostic"))
            }) as PictureJob
        };
        let exact = instance.shared.admit(id, None, job("exact"))?;
        let interactive_a = instance.shared.admit(id, Some(a.id), job("a"))?;
        let interactive_b = instance.shared.admit(id, Some(b.id), job("b"))?;
        release.send(())?;
        for expected in ["a", "exact", "b"] {
            assert_eq!(started.recv_timeout(Duration::from_secs(5))?, expected);
        }
        for request in [running, exact, interactive_a, interactive_b] {
            assert!(matches!(request.wait().outcome, RenderOutcome::Failed(_)));
        }
        Ok(())
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn public_requests_deliver_independent_retained_pictures() -> Result<()> {
        let project = |color: [u8; 3]| -> Result<Project> {
            Ok(serde_json::from_value(serde_json::json!({
                "size": [16, 8],
                "fps": [24, 1],
                "shots": [{"duration": 8, "background": {"color": color}}]
            }))?)
        };
        let picture = |request: RenderRequest, snapshot: &RenderSnapshot| -> Result<Frame> {
            let expected = request.id();
            let completion = request.wait();
            assert_eq!(completion.request, expected);
            assert_eq!(completion.snapshot, snapshot.id());
            assert!(completion.adapter.unwrap().ends_with("(Metal)"));
            let RenderOutcome::Picture(frame) = completion.outcome else {
                panic!("request did not return a picture");
            };
            assert_eq!(frame.trace.revision, snapshot.id().revision);
            assert_eq!(frame.size, [8, 4]);
            Ok(frame)
        };
        let runtime = RenderInstance::new(RenderBackend::Metal, 3)?;
        let a = runtime.open_session()?;
        let b = runtime.open_session()?;
        let mut edit = project([255, 0, 0])?;
        let original = a.snapshot(&edit, 7, RenderSource::Project)?;
        let other = b.snapshot(&project([0, 0, 255])?, 7, RenderSource::Project)?;
        let sample = || SampleTime::Frame(3);
        let bounds = [8, 8];
        assert!(matches!(
            a.submit(&other, sample(), bounds),
            Err(AdmissionError::Invalid(_))
        ));
        assert!(matches!(
            a.submit(&original, SampleTime::Frame(8), bounds),
            Err(AdmissionError::Invalid(_))
        ));
        assert!(matches!(
            a.submit(&original, sample(), [0, 1]),
            Err(AdmissionError::Invalid(_))
        ));
        let first = a.submit(&original, sample(), bounds)?;
        let second = b.submit(&other, sample(), bounds)?;
        edit.shots[0].background.as_mut().unwrap().color = [0, 255, 0];
        let revision = a.snapshot(&edit, 8, RenderSource::Project)?;
        let third = a.submit(&revision, sample(), bounds)?;

        let original_picture = picture(first, &original)?;
        let other_picture = picture(second, &other)?;
        assert_eq!(&other_picture.rgba[..4], &[0, 0, 255, 255]);
        assert_eq!(&picture(third, &revision)?.rgba[..4], &[0, 255, 0, 255]);
        let other_again = picture(b.submit(&other, sample(), bounds)?, &other)?;
        assert_eq!(other_again.trace.worker, other_picture.trace.worker);
        assert_eq!(&original_picture.rgba[..4], &[255, 0, 0, 255]);
        Ok(())
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn fitted_cover_renders_a_dense_scene() -> Result<()> {
        use std::fmt::Write as _;

        let directory = tempfile::tempdir()?;
        let mut artwork = String::from(
            r##"<scene width="1920" height="1080" frame-rate="24" background="#0000FFFF">"##,
        );
        for y in 0..40 {
            for x in 0..70 {
                write!(
                    artwork,
                    r##"<shape translate-x="{}" translate-y="{}"><rect width="8" height="8"/>
                    <fill><paint><solid color="#00FF00FF"/></paint></fill></shape>"##,
                    27 + 24 * x,
                    27 + 24 * y,
                )?;
            }
        }
        artwork.push_str("</scene>");
        std::fs::write(directory.path().join("artwork.nothing"), artwork)?;
        let cover = directory.path().join("thumbnail.nothing");
        std::fs::write(
            &cover,
            r#"<scene width="1920" height="1080" frame-rate="24">
                <sequence href="artwork.nothing" begin="0f" dur="1f" source-start="0s"/>
            </scene>"#,
        )?;

        let instance = RenderInstance::new(RenderBackend::Metal, 1)?;
        let session = instance.open_session()?;
        let snapshot = session.open_snapshot(&cover, 0, RenderSource::Project, false)?;
        let completion = session
            .submit(&snapshot, SampleTime::Frame(0), [320, 180])?
            .wait();
        let frame = match completion.outcome {
            RenderOutcome::Picture(frame) => frame,
            RenderOutcome::Failed(error) => return Err(error),
            RenderOutcome::Cancelled => anyhow::bail!("cover render was cancelled"),
        };
        assert_eq!(frame.size, [320, 180]);
        assert_eq!(frame.trace.graphics.ncf_gpu_paints, 1);
        assert_eq!(&frame.rgba[..4], &[0, 0, 255, 255]);
        let center = (4 * 320 + 4) * 4;
        assert_eq!(&frame.rgba[center..center + 4], &[0, 255, 0, 255]);
        Ok(())
    }

    #[test]
    fn dropping_instance_leaves_cancelled_outcomes_readable() -> Result<()> {
        let instance = RenderInstance::new(RenderBackend::Auto, 2)?;
        let session = instance.open_session()?;
        let id = snapshot(&session);
        let (job, entered, release) = blocked();
        let running = instance.shared.admit(id, None, job)?;
        entered.recv_timeout(Duration::from_secs(5))?;
        let queued = instance.shared.admit(id, None, fail())?;

        let close = thread::spawn(move || drop(instance));
        wait_for_publication(&queued);
        assert!(matches!(queued.wait().outcome, RenderOutcome::Cancelled));
        assert!(matches!(running.wait().outcome, RenderOutcome::Cancelled));
        release.send(())?;
        close.join().unwrap();
        assert!(session.open_stream().is_err());
        Ok(())
    }

    /// Every edit opens another engine, and playback, exports and thumbnails
    /// have engines of their own.
    #[test]
    fn two_engines_can_work_at_the_same_time() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let scene = |name, content: String| {
            let path = folder.path().join(name);
            let xml = format!(r#"<scene width="60" height="60">{content}</scene>"#);
            std::fs::write(&path, xml)?;
            SourceSnapshot::open(&path, &Default::default())
        };
        let dot = |number: usize| {
            let (x, y) = (number % 20 * 3, number / 20 * 3);
            format!(
                r##"<shape>
                    <rect anchor-u="0" anchor-v="0" offset-x="{x}" offset-y="{y}" width="3" height="3"/>
                    <fill><paint><solid color="#FF0000FF"/></paint></fill>
                </shape>"##
            )
        };
        let mut heavy: String = (0..400).map(dot).collect();
        for _ in 0..8 {
            heavy = format!(r#"<group><filter><blur sigma="1"/></filter>{heavy}</group>"#);
        }
        let scenes = [
            scene("heavy.nothing", heavy)?,
            scene("small.nothing", dot(0))?,
        ];
        let paint = |scene: &SourceSnapshot| -> Result<_> {
            Ok(scene.prepare(RenderBackend::Auto)?.render(0)?.rgba)
        };
        let ten_times = |scene| -> Result<()> {
            let first = paint(scene)?;
            ensure!(first.contains(&255), "nothing was painted");
            for _ in 1..10 {
                ensure!(paint(scene)? == first, "it looks different");
            }
            Ok(())
        };
        thread::scope(|scope| {
            let both = (scenes.each_ref()).map(|scene| scope.spawn(move || ten_times(scene)));
            both.into_iter().try_for_each(|one| one.join().unwrap())
        })
    }
}
