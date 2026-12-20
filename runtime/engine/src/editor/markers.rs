//! Authored timeline cues. Inspection projects them without changing their owner.
use super::{Drafts, EditResult, EditorError, EditorSession, ROOT, Target};
use crate::project::{MarkerOwner, normalize, relative};
use anyhow::{Context, ensure};
use nothing_format::index::{Marker, MarkerSpan, edit_marker, read_markers};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

pub(super) struct MarkerEdit {
    file: PathBuf,
    id: String,
    row: Option<MarkerOwner>,
    before: Option<Marker>,
    after: Option<Marker>,
}

impl MarkerEdit {
    pub(super) fn capture(
        file: PathBuf,
        id: &str,
        previous: &[u8],
        next: &[u8],
    ) -> anyhow::Result<Self> {
        let find = |bytes: &[u8]| -> anyhow::Result<_> {
            Ok(read_markers(std::str::from_utf8(bytes)?)?
                .into_iter()
                .find(|site| site.marker.id == id))
        };
        let before = find(previous)?;
        let after = find(next)?;
        let row = match (&before, &after) {
            (Some(site), _) => site
                .placement_line
                .map(|line| MarkerOwner::at_line(previous, line))
                .transpose()?,
            (None, Some(site)) => site
                .placement_line
                .map(|line| MarkerOwner::at_line(next, line))
                .transpose()?,
            (None, None) => None,
        };
        Ok(Self {
            file,
            id: id.into(),
            row,
            before: before.map(|site| site.marker),
            after: after.map(|site| site.marker),
        })
    }

    pub(super) fn apply_undo(&self, files: &mut Drafts) -> anyhow::Result<()> {
        let bytes = files
            .get(&self.file)
            .context("the marker timeline is no longer open")?;
        let current = read_markers(std::str::from_utf8(bytes)?)?
            .into_iter()
            .find(|site| site.marker.id == self.id);
        ensure!(
            current.as_ref().map(|site| &site.marker) == self.after.as_ref(),
            "marker {} was changed by another edit",
            self.id
        );
        let line = self
            .row
            .as_ref()
            .map(|row| row.resolve_line(bytes))
            .transpose()?;
        if let Some(current) = current {
            ensure!(
                current.placement_line == line,
                "marker {} changed owner",
                self.id
            );
        }
        let patched = edit_marker(bytes, &self.id, self.before.as_ref(), line)?;
        files.insert(self.file.clone(), patched.into());
        Ok(())
    }

    pub(super) fn reversed(mut self) -> Self {
        std::mem::swap(&mut self.before, &mut self.after);
        self
    }
}

impl EditorSession {
    pub(super) fn install_marker_metadata(
        &mut self,
        files: super::Draft,
    ) -> Result<crate::RevisionChange, EditorError> {
        if self.check_disk().is_err() {
            return Err(self.disk_conflict());
        }
        let snapshot = &self.viewer.snapshot;
        let document = snapshot
            .document
            .with_timeline_markers(&self.path, &self.working, &files);
        let inputs = snapshot.inputs.with_saved_authoring(&self.saved_inputs);
        if self.check_disk().is_err() {
            return Err(self.disk_conflict());
        }
        let change = self
            .viewer
            .accept_metadata(document.map_err(EditorError::operation)?, inputs)
            .map_err(EditorError::operation)?;
        self.working = files;
        self.hover = None;
        self.measurement = None;
        self.hud_version += 1;
        Ok(change)
    }

    pub(super) fn has_marker(&self, file: &Path, id: &str) -> bool {
        self.inspection().has_marker(file, id)
    }

    pub(super) fn add_marker(
        &mut self,
        scope: &str,
        occurrence: Option<&str>,
        id: Option<String>,
        span: MarkerSpan,
        label: Option<String>,
    ) -> Result<EditResult, EditorError> {
        let result = (|| -> anyhow::Result<_> {
            let file = if scope == ROOT {
                self.path.clone()
            } else {
                let key = self
                    .composition_of(scope)
                    .context("unknown timeline scope")?;
                self.viewer
                    .snapshot
                    .document
                    .composition_index(key)
                    .context("the timeline is not open")?
                    .to_owned()
            };
            let placement_line = occurrence
                .map(|path| {
                    let row = self
                        .inspection()
                        .placement(path)
                        .context("unknown marker placement")?;
                    let site = self.row_site(path);
                    ensure!(
                        site.file == file && site.holder == if scope == ROOT { "" } else { scope },
                        "the marker placement is outside the named timeline scope"
                    );
                    row.row_line.context("this placement cannot own a marker")
                })
                .transpose()?;
            let bytes = self
                .working
                .get(&file)
                .context("the marker timeline is not open")?;
            let existing = read_markers(std::str::from_utf8(bytes)?)?;
            let used = |id: &str| existing.iter().any(|site| site.marker.id == id);
            let id = match id {
                Some(id) => {
                    ensure!(!used(&id), "marker {id:?} already exists");
                    id
                }
                None => (1..=existing.len() + 1)
                    .map(|n| format!("marker-{n}"))
                    .find(|id| !used(id))
                    .expect("one ID is free"),
            };
            let change = Marker { id, span, label };
            let next = edit_marker(bytes, &change.id, Some(&change), placement_line)?;
            Ok((file, change.id, next))
        })();
        let (file, id, next) = result.map_err(EditorError::operation)?;
        self.install_marker(file, id, next)
    }

    pub(super) fn set_marker(
        &mut self,
        file: PathBuf,
        id: String,
        span: MarkerSpan,
        label: Option<String>,
    ) -> Result<EditResult, EditorError> {
        if !self.has_marker(&file, &id) {
            return Err(EditorError::new("invalidTarget", "unknown timeline marker"));
        }
        let file = normalize(&self.root().join(file));
        let change = Marker { id, span, label };
        let next = edit_marker(&self.working[&file], &change.id, Some(&change), None)
            .map_err(EditorError::operation)?;
        self.install_marker(file, change.id, next)
    }

    fn install_marker(
        &mut self,
        file: PathBuf,
        id: String,
        next: Vec<u8>,
    ) -> Result<EditResult, EditorError> {
        if self.working[&file].as_ref() == next {
            return Ok(self.result(None));
        }
        let relative = PathBuf::from(relative(self.root(), &file));
        let marker_edit = MarkerEdit::capture(file.clone(), &id, &self.working[&file], &next)
            .map_err(EditorError::operation)?;
        let mut files = Drafts::clone(&self.working);
        files.insert(file, next.into());
        let (previous, selection) = self.edit_baseline();
        let change = self.install_marker_metadata(Arc::new(files))?;
        self.change_selection(vec![Target::Marker { file: relative, id }]);
        self.remember_markers(previous, selection, vec![marker_edit]);
        Ok(self.result_with_change(None, change))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{EditorCommand, EditorTransition};
    use nothing_format::index::MarkerTime;
    use std::{fs, sync::mpsc, time::Duration};

    #[test]
    fn marker_commit_finishes_while_the_preview_worker_is_held() -> anyhow::Result<()> {
        let folder = tempfile::tempdir()?;
        fs::write(
            folder.path().join("composition.timeline"),
            "composition fps 24/1 size 32x16\n[0,8) V1 plate.nothing\n",
        )?;
        fs::write(
            folder.path().join("plate.nothing"),
            r##"<scene background="#123456ff"/>"##,
        )?;
        let mut editor = EditorSession::open(folder.path())?;
        let parked = editor.render(0, 0)?;
        let (release, done) = editor.viewer().controller.hold_worker_for_test()?;
        let stats = editor.viewer().controller.frame_cache().unwrap().stats();
        let reply = editor.dispatch_with_picture(EditorCommand::AddMarker {
            revision: 0,
            scope: ROOT.into(),
            occurrence: None,
            marker_id: None,
            span: MarkerSpan::Point {
                at: MarkerTime::Frames { frame: 2 },
            },
            label: None,
        })?;
        assert!(matches!(
            reply.transition,
            Some(EditorTransition::Metadata(_))
        ));
        assert!(matches!(done.try_recv(), Err(mpsc::TryRecvError::Empty)));
        assert_eq!(
            editor
                .viewer()
                .controller
                .frame_cache()
                .unwrap()
                .stats()
                .misses,
            stats.misses
        );
        release.send(())?;
        done.recv_timeout(Duration::from_secs(5))?;
        let fresh = editor.render(1, 3)?;
        assert_eq!(fresh.trace.worker, parked.trace.worker);
        assert_eq!(fresh.trace.revision, 1);
        Ok(())
    }
}
