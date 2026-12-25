//! Observe the inputs consulted by the authoring loader. A settled change is a
//! hint to try a new candidate. The host accepts a revision only after validation.
use crate::{AuthoringDocument, Project, project::Drafts};
use anyhow::{Context, Result, ensure};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, SystemTime},
};

/// Files observed while reading one candidate, sampled before each input's first use.
/// Keep the authored path so a rename or symlink replacement is visible to the watcher.
#[derive(Clone, Debug, Default)]
pub struct ProjectInputs {
    files: BTreeMap<PathBuf, Option<FileStamp>>,
    // One file can contribute to multiple placements and outputs.
    resources: BTreeMap<PathBuf, BTreeSet<InputOwner>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) enum InputOwner {
    Authoring,
    ProjectPicture,
    Shot(usize),
    Overlay(usize),
    Audio(usize),
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) struct FileStamp {
    size: u64,
    modified: Option<SystemTime>,
    #[cfg(unix)]
    identity: (u64, u64),
    #[cfg(unix)]
    changed: (i64, i64),
}

pub(crate) fn stamp(path: &Path) -> Option<FileStamp> {
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt;
    let file = fs::metadata(path).ok()?;
    Some(FileStamp {
        size: file.len(),
        modified: file.modified().ok(),
        #[cfg(unix)]
        identity: (file.dev(), file.ino()),
        #[cfg(unix)]
        changed: (file.ctime(), file.ctime_nsec()),
    })
}

impl ProjectInputs {
    /// Existing inputs observed on this load, by absolute authored path.
    /// Absent optional files still participate in change detection.
    pub fn paths(&self) -> impl Iterator<Item = &Path> {
        self.files
            .iter()
            .filter_map(|(path, stamp)| stamp.as_ref().map(|_| path.as_path()))
    }

    /// A rejected candidate carries its partial input set in the error chain.
    pub fn load(path: &Path) -> Result<(AuthoringDocument, Self)> {
        Self::load_candidate(path, None, None)
    }

    /// Evaluate a draft of the opened index while observing the same on-disk dependencies.
    pub fn load_with_index(path: &Path, bytes: &[u8]) -> Result<(AuthoringDocument, Self)> {
        let entry = Project::entry_path(&std::path::absolute(path)?);
        Self::load_with_drafts(path, &Drafts::from([(entry, bytes.into())]))
    }

    /// Evaluate unsaved index files, each in place of its file on disk.
    pub fn load_with_drafts(path: &Path, drafts: &Drafts) -> Result<(AuthoringDocument, Self)> {
        Self::load_candidate(path, Some(drafts), None)
    }

    /// Load the next revision, with the option to reuse unchanged prepared media.
    pub(crate) fn load_candidate(
        path: &Path,
        drafts: Option<&Drafts>,
        previous: Option<&AuthoringDocument>,
    ) -> Result<(AuthoringDocument, Self)> {
        Self::read_document(path, |path, observe| {
            AuthoringDocument::load_observed(path, None, drafts, previous, observe)
        })
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn load_opening(
        path: &Path,
        opening: &mut crate::render::ncf::OpeningMedia,
    ) -> Result<(AuthoringDocument, Self)> {
        Self::read_document(path, |path, observe| {
            AuthoringDocument::load_opening(path, observe, opening)
        })
    }

    fn read_document(
        path: &Path,
        load: impl FnOnce(&Path, &mut dyn FnMut(&Path, InputOwner)) -> Result<AuthoringDocument>,
    ) -> Result<(AuthoringDocument, Self)> {
        let path = std::path::absolute(path)?;
        let mut inputs = Self::default();
        match load(&path, &mut |path, owner| {
            inputs.observe(path);
            if owner != InputOwner::Authoring {
                inputs
                    .resources
                    .entry(path.to_owned())
                    .or_default()
                    .insert(owner);
            }
        }) {
            Ok(document) => Ok((document, inputs)),
            Err(error) => Err(error.context(inputs)),
        }
    }

    /// After a saved draft replaces the opened index, retain the observed dependencies
    /// and update only the committed file's observation.
    pub fn refresh_index_observation(&mut self, path: &Path) -> Result<()> {
        self.refresh_observation(&Project::entry_path(&std::path::absolute(path)?))
    }

    /// The same for any index file the loader read, by the path it opened.
    pub fn refresh_observation(&mut self, file: &Path) -> Result<()> {
        let observed = self
            .files
            .get_mut(file)
            .with_context(|| format!("index was not observed: {}", file.display()))?;
        *observed = stamp(file);
        Ok(())
    }

    /// Take on what another load read that this one did not, as that load saw it.
    pub fn adopt(&mut self, other: &Self) {
        for (path, stamp) in &other.files {
            self.files
                .entry(path.clone())
                .or_insert_with(|| stamp.clone());
        }
        for (path, owners) in &other.resources {
            self.resources
                .entry(path.clone())
                .or_default()
                .extend(owners);
        }
    }

    /// A value-only draft keeps the accepted dependency graph. Reuse the
    /// observed authorship stamps from writeback without reobserving assets.
    pub(crate) fn with_saved_authoring(&self, saved: &Self) -> Self {
        let mut inputs = self.clone();
        for (path, stamp) in &mut inputs.files {
            if !inputs.resources.contains_key(path)
                && let Some(written) = saved.files.get(path)
            {
                stamp.clone_from(written);
            }
        }
        inputs
    }

    pub(crate) fn observe(&mut self, path: &Path) {
        self.files.entry(path.into()).or_insert_with(|| stamp(path));
    }

    // Compare direct binary inputs independently of authoring files. The resolved
    // project already captures the meaning of a scene or index edit.
    pub(crate) fn changed_resources(&self, other: &Self) -> BTreeSet<InputOwner> {
        let mut owners = BTreeSet::new();
        for (path, uses) in &self.resources {
            let stamp = self.files.get(path).and_then(Option::as_ref);
            if stamp.is_none() || stamp != other.files.get(path).and_then(Option::as_ref) {
                owners.extend(uses);
            }
        }
        owners
    }

    pub(crate) fn observed(&self) -> bool {
        !self.files.is_empty()
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn same_file(&self, previous: &Self, path: &Path) -> bool {
        let stamp = self.files.get(path).and_then(Option::as_ref);
        stamp.is_some() && stamp == previous.files.get(path).and_then(Option::as_ref)
    }

    /// A scoped source edit must account for every path that reads its bytes.
    #[cfg(all(feature = "host-audio", unix))]
    pub(crate) fn has_artwork_alias(&self, path: &Path) -> bool {
        let Some(original) = self.files.get(path).and_then(Option::as_ref) else {
            return false;
        };
        self.files.iter().any(|(candidate, observed)| {
            candidate != path
                && Project::is_ncf(candidate)
                && observed
                    .as_ref()
                    .is_some_and(|other| original.identity == other.identity)
        })
    }

    pub(crate) fn check_file(&self, path: &Path) -> Result<()> {
        let before = self.files.get(path).with_context(|| {
            format!(
                "input was outside the accepted project revision: {}",
                path.display()
            )
        })?;
        ensure!(
            *before == stamp(path),
            "input changed since loading {}",
            path.display()
        );
        Ok(())
    }

    /// Call immediately before accepting the candidate to detect edits made during preparation.
    pub fn check(&self) -> Result<()> {
        for (path, before) in &self.files {
            ensure!(
                *before == stamp(path),
                "input changed while loading {}",
                path.display()
            );
        }
        Ok(())
    }
}

// Preserve the observed subset on failures so creating a missing leaf or asset can trigger a retry.
impl fmt::Display for ProjectInputs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("read project inputs")
    }
}

enum Baseline {
    Accepted(ProjectInputs),
    Rejected(ProjectInputs),
}

struct Observations {
    accepted_paths: BTreeSet<PathBuf>,
    seen: BTreeMap<PathBuf, Option<FileStamp>>,
    dirty: bool,
}

impl Observations {
    fn new(inputs: ProjectInputs) -> Self {
        Self {
            accepted_paths: inputs.files.keys().cloned().collect(),
            seen: inputs.files,
            dirty: false,
        }
    }

    fn reset(&mut self, update: Baseline) {
        match update {
            Baseline::Accepted(inputs) => *self = Self::new(inputs),
            Baseline::Rejected(inputs) => {
                // Keep the active project's inputs, along with the most recent attempted
                // candidate. A newly referenced missing asset can then be repaired alone.
                self.seen
                    .retain(|path, _| self.accepted_paths.contains(path));
                self.seen.extend(inputs.files);
                self.dirty = false;
            }
        }
    }

    fn scan(&mut self, pending: &AtomicBool) {
        let mut changed = false;
        for (path, previous) in &mut self.seen {
            let current = stamp(path);
            if current != *previous {
                *previous = current;
                changed = true;
            }
        }
        if changed {
            self.dirty = true;
            pending.store(false, Ordering::Relaxed);
        } else if std::mem::take(&mut self.dirty) {
            pending.store(true, Ordering::Relaxed);
        }
    }
}

/// One worker per watching session. Sampling happens off the presentation thread.
/// An unread hint persists until consumed or superseded by a newer save/baseline.
pub struct ProjectWatch {
    updates: Sender<(Baseline, Arc<AtomicBool>)>,
    pending: Arc<AtomicBool>,
}

impl ProjectWatch {
    pub fn new(inputs: &ProjectInputs) -> Result<Self> {
        Self::start(inputs, Duration::from_millis(250))
    }

    fn start(inputs: &ProjectInputs, interval: Duration) -> Result<Self> {
        let (updates, receiver) = mpsc::channel();
        let pending = Arc::new(AtomicBool::new(false));
        let mut signal = Arc::clone(&pending);
        let mut observations = Observations::new(inputs.clone());
        thread::Builder::new()
            .name("project-watch".into())
            .spawn(move || {
                loop {
                    match receiver.recv_timeout(interval) {
                        Ok((update, next_signal)) => {
                            observations.reset(update);
                            signal = next_signal;
                        }
                        Err(RecvTimeoutError::Timeout) => observations.scan(&signal),
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
            })
            .context("start project watcher")?;
        Ok(Self { updates, pending })
    }

    /// Leave the hint pending while an export or another reload owns the session.
    pub fn take_changed(&self) -> bool {
        self.pending.swap(false, Ordering::Relaxed)
    }

    pub fn accepted(&mut self, inputs: &ProjectInputs) {
        self.update(Baseline::Accepted(inputs.clone()));
    }

    pub fn rejected(&mut self, error: &anyhow::Error) {
        if let Some(inputs) = error.downcast_ref::<ProjectInputs>() {
            self.update(Baseline::Rejected(inputs.clone()));
        }
    }

    fn update(&mut self, update: Baseline) {
        // A scan already running against the old baseline may finish after this call.
        // Give it a separate signal so it cannot mark this newer baseline dirty.
        self.pending = Arc::new(AtomicBool::new(false));
        self.updates
            .send((update, Arc::clone(&self.pending)))
            .expect("project watcher stopped while session is open");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placed_files_and_assets_follow_the_loader_through_nested_artwork() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let root = directory.path();
        fs::create_dir(root.join("part"))?;
        fs::write(
            root.join("composition.timeline"),
            "composition fps 24/1 size 64x36\n[0,8) V1 part\n",
        )?;
        fs::write(
            root.join("part/composition.timeline"),
            "composition fps 24/1 size 64x36\n[0,8) V1 parent.nothing\n",
        )?;
        fs::write(
            root.join("part/parent.nothing"),
            "<scene frame-rate='24'><sequence href='child.nothing' begin='0f' dur='8f' source-start='0s'/></scene>",
        )?;
        fs::write(
            root.join("part/child.nothing"),
            "<scene><shape><rect width='8' height='8'/><fill><paint><image href='picture.svg'/></paint></fill><filter><shader href='looks/dusk.wgsl'/></filter></shape></scene>",
        )?;
        fs::create_dir(root.join("part/looks"))?;
        fs::write(
            root.join("part/looks/dusk.wgsl"),
            "fn effect(p: vec2f, color: vec4f) -> vec4f { return color; }",
        )?;
        fs::write(
            root.join("part/picture.svg"),
            "<svg xmlns='http://www.w3.org/2000/svg' width='8' height='8'><path d='M0 0H8V8H0Z'/></svg>",
        )?;
        let (_, inputs) = ProjectInputs::load(root)?;
        let expected = [
            "composition.timeline",
            "part/composition.timeline",
            "part/parent.nothing",
            "part/child.nothing",
            "part/picture.svg",
            "part/looks/dusk.wgsl",
        ]
        .map(|relative| root.join(relative));
        assert_eq!(
            inputs.paths().map(Path::to_owned).collect::<BTreeSet<_>>(),
            BTreeSet::from(expected)
        );
        inputs.check()
    }

    #[test]
    fn missing_leaf_repair_and_same_size_atomic_replacement_invalidate_observations() -> Result<()>
    {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let entry = root.join("composition.timeline");
        fs::write(
            &entry,
            "composition fps 30/1 size 64x36\n[0,5) V1 new.nothing\n",
        )?;
        let failure = ProjectInputs::load(root).err().expect("missing detail");
        let inputs = failure.downcast_ref::<ProjectInputs>().unwrap();
        let leaf = root.join("new.nothing");
        assert_eq!(inputs.files[&leaf], None);
        inputs.check()?;
        fs::create_dir_all(root)?;
        fs::write(&leaf, r##"<scene background="#eeeeeeff"/>"##)?;
        assert!(inputs.check().is_err());

        let (_, repaired) = ProjectInputs::load(root)?;
        repaired.check()?;
        let replacement = root.join("next");
        fs::copy(&leaf, &replacement)?;
        fs::rename(replacement, leaf)?;
        assert!(repaired.check().is_err());
        Ok(())
    }

    #[test]
    fn saves_coalesce_until_quiet_and_a_deferred_hint_is_delivered_once() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("input");
        fs::write(&path, "a")?;
        let mut inputs = ProjectInputs::default();
        inputs.observe(&path);
        let mut observations = Observations::new(inputs);
        let pending = AtomicBool::new(false);
        fs::write(temp.path().join("notes"), "unrelated")?;
        observations.scan(&pending);
        observations.scan(&pending);
        assert!(!pending.load(Ordering::Relaxed));

        for edit in ["second", "third"] {
            fs::write(&path, edit)?;
            observations.scan(&pending);
            assert!(!pending.load(Ordering::Relaxed));
        }
        observations.scan(&pending);
        observations.scan(&pending);
        assert!(pending.swap(false, Ordering::Relaxed));
        observations.scan(&pending);
        assert!(!pending.load(Ordering::Relaxed));
        Ok(())
    }

    #[test]
    fn worker_follows_rejected_and_accepted_candidates_and_detects_save_during_load() -> Result<()>
    {
        use std::time::Instant;
        let wait = |watch: &ProjectWatch| -> Result<()> {
            let end = Instant::now() + Duration::from_secs(3);
            while !watch.take_changed() {
                ensure!(Instant::now() < end, "watcher missed a settled change");
                thread::sleep(Duration::from_millis(2));
            }
            Ok(())
        };
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let entry = root.join("composition.timeline");
        let write_index = |name: &str| {
            fs::write(
                &entry,
                format!("composition fps 30/1 size 64x36\n[0,5) V1 {name}.nothing\n"),
            )
        };
        fs::create_dir_all(root)?;
        fs::write(
            root.join("old.nothing"),
            r##"<scene background="#ffffffff"/>"##,
        )?;
        write_index("old")?;
        let (_, initial) = ProjectInputs::load(root)?;
        let mut watch = ProjectWatch::start(&initial, Duration::from_millis(5))?;
        write_index("new")?;
        wait(&watch)?;
        let failure = ProjectInputs::load(root).err().expect("new detail missing");
        // Repair happens before the session delivers feedback to the worker.
        let leaf = root.join("new.nothing");
        fs::write(&leaf, r##"<scene background="#eeeeeeff"/>"##)?;
        watch.rejected(&failure);
        wait(&watch)?;
        let (_, candidate) = ProjectInputs::load(root)?;
        fs::write(&leaf, r##"<scene background="#ffffffff"/> "##)?;
        watch.accepted(&candidate);
        wait(&watch)?;
        Ok(())
    }
}
