//! One private artwork request in flight, with the newest unsent edit held by
//! its gesture. Selection-only changes reuse the same completed picture.

use super::{EditorError, EditorSession};
use crate::{Frame, RenderFidelity, host::Viewer, render::ncf::ArtworkPatch};
use std::{
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};

type Picture = Result<Frame, EditorError>;

#[derive(Default)]
pub(super) struct ArtworkPreview {
    picture_target_generation: u64,
    /// Whether the presenter takes drafts. It says so whenever it asks. An edit
    /// that starts before it asks goes by its last answer.
    pub(super) drafts: bool,
    work: Option<(Asked, mpsc::Receiver<anyhow::Result<Frame>>)>,
    submitted: u64,
    completed: Option<(Asked, Picture)>,
}

/// Which edit a picture is for, and whether it may be a draft.
#[derive(Clone, Copy)]
struct Asked {
    sequence: u64,
    draft: bool,
}

impl ArtworkPreview {
    pub(super) fn poll(
        &mut self,
        viewer: &Viewer,
        frame: u32,
        sequence: u64,
        patch: &Arc<ArtworkPatch>,
    ) {
        let generation = viewer.picture_target_generation();
        if self.picture_target_generation != generation {
            *self = Self {
                picture_target_generation: generation,
                drafts: self.drafts,
                ..Self::default()
            };
        }
        if let Some((asked, receiver)) = self.work.take() {
            let result = match receiver.try_recv() {
                Ok(result) => result.map_err(EditorError::operation),
                Err(mpsc::TryRecvError::Empty) => {
                    self.work = Some((asked, receiver));
                    return;
                }
                Err(mpsc::TryRecvError::Disconnected) => Err(EditorError::new(
                    "noPreview",
                    "the render worker closed the preview",
                )),
            };
            self.completed = Some((asked, result));
        }
        if !self.drafts && self.shows_draft() {
            // The edit rests, so its finished picture is wanted, too.
            self.completed = None;
            self.submitted = 0;
        }
        if sequence <= self.submitted {
            return;
        }
        let draft = self.drafts;
        let asked = Asked { sequence, draft };
        match viewer.request_artwork_preview(Arc::clone(patch), frame, draft) {
            Ok(Some(receiver)) => {
                self.work = Some((asked, receiver));
                self.submitted = sequence;
            }
            Ok(None) => {}
            Err(error) => {
                self.completed = Some((asked, Err(EditorError::operation(error))));
                self.submitted = sequence;
            }
        }
    }

    /// Whether the completed picture is a draft that a finished one can follow.
    fn shows_draft(&self) -> bool {
        matches!(&self.completed, Some((asked, Ok(picture)))
            if asked.draft && picture.render.fidelity == RenderFidelity::Draft)
    }

    pub(super) fn after(
        &self,
        after: u64,
        latest: u64,
    ) -> Option<Result<(u64, Frame), EditorError>> {
        let (Asked { sequence, .. }, picture) = self.completed.as_ref()?;
        (*sequence > after && (picture.is_ok() || *sequence == latest))
            .then(|| picture.clone().map(|picture| (*sequence, picture)))
    }
}

impl EditorSession {
    fn preview_sequence(&self, revision: u64, frame: u32, gesture: u64) -> Option<u64> {
        if self.viewer.snapshot.revision != revision {
            return None;
        }
        self.text_edit
            .as_ref()
            .and_then(|held| held.preview_sequence(frame, gesture))
            .or_else(|| self.transform.as_ref()?.preview_sequence(frame, gesture))
    }

    #[doc(hidden)]
    pub fn editor_preview_active(&self, revision: u64, frame: u32, gesture: u64) -> bool {
        self.preview_sequence(revision, frame, gesture).is_some()
    }

    /// The picture of an edit that is newer than `after`, once it is there. With `draft`
    /// it may be one.
    #[doc(hidden)]
    pub fn take_editor_preview(
        &mut self,
        revision: u64,
        frame: u32,
        gesture: u64,
        after: u64,
        draft: bool,
    ) -> Option<Result<(u64, Frame), EditorError>> {
        let latest = self.preview_sequence(revision, frame, gesture)?;
        let preview = if let Some(held) = self.text_edit.as_mut() {
            held.preview().drafts = draft;
            held.poll_preview(&self.viewer);
            held.preview()
        } else {
            let held = self.transform.as_mut()?;
            held.preview().drafts = draft;
            held.poll_preview(&self.viewer);
            held.preview()
        };
        preview.after(after, latest)
    }

    pub(super) fn wait_artwork_preview(
        &mut self,
        revision: u64,
        frame: u32,
        gesture: u64,
        sequence: u64,
    ) -> Result<(u64, Frame), EditorError> {
        if sequence == 0
            || self
                .preview_sequence(revision, frame, gesture)
                .is_none_or(|latest| sequence > latest)
        {
            return Err(EditorError::new(
                "noPreview",
                "the requested editor preview is not active",
            ));
        }
        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline {
            let after = sequence - 1;
            if let Some(result) = self.take_editor_preview(revision, frame, gesture, after, false) {
                return result;
            }
            thread::sleep(Duration::from_millis(1));
        }
        Err(EditorError::new(
            "noPreview",
            "timed out waiting for the editor preview",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        RenderFidelity::{Draft, Raster},
        editor::Saving,
    };
    use serde_json::{Value, json};

    fn run(editor: &mut EditorSession, command: Value) -> anyhow::Result<Value> {
        let reply = editor.dispatch(serde_json::from_value(command)?);
        reply.map_err(|error| anyhow::anyhow!("{}: {}", error.code, error.message))
    }

    #[test]
    fn a_moving_layer_is_a_draft_where_one_is_taken_and_finished_where_it_rests()
    -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("badge.nothing");
        std::fs::write(
            &path,
            r##"<scene width="96" height="64" frame-rate="24" background="#102030FF">
                <shape translate-x="40" translate-y="30"><ellipse rx="20.5" ry="18.5"/>
                <fill><paint><solid color="#FFC070FF"/></paint></fill></shape>
            </scene>"##,
        )?;
        let mut editor = EditorSession::open_saving(&path, Saving::Manual)?;
        let begin = json!({"op":"beginTransform","revision":0,"frame":0,"point":[40, 30]});
        let held = run(&mut editor, begin)?;
        let gesture = held["transform"]["gesture"].as_u64().unwrap();
        let drag_to = |editor: &mut EditorSession, x: f64| -> anyhow::Result<u64> {
            let update = json!({"op":"updateTransform","revision":0,"point":[x, 30]});
            let moved = run(editor, update)?;
            Ok(moved["state"]["transform"]["sequence"].as_u64().unwrap())
        };
        let show = |editor: &mut EditorSession, sequence, draft| {
            loop {
                let after = sequence - 1;
                if let Some(result) = editor.take_editor_preview(0, 0, gesture, after, draft) {
                    let (shown, picture) = result.unwrap();
                    assert_eq!(shown, sequence);
                    return (picture.render.fidelity, picture.rgba);
                }
                thread::sleep(Duration::from_millis(1));
            }
        };
        // Nobody has asked for drafts yet.
        let sequence = drag_to(&mut editor, 43.3)?;
        assert_eq!(show(&mut editor, sequence, true).0, Raster);
        let sequence = drag_to(&mut editor, 47.7)?;
        let draft = show(&mut editor, sequence, true);
        assert_eq!(draft.0, Draft);
        // The same edit, once the pointer rests.
        let finished = show(&mut editor, sequence, false);
        assert_eq!(finished.0, Raster);
        assert_ne!(finished.1, draft.1);
        let again = show(&mut editor, sequence, false);
        assert!(Arc::ptr_eq(&again.1, &finished.1));
        Ok(())
    }
}
