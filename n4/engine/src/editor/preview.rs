//! One private artwork request in flight, with the newest unsent edit held by
//! its gesture. Selection-only changes reuse the same completed picture.

use super::{EditorError, EditorSession};
use crate::{Frame, host::Viewer, render::ncf::ArtworkPatch};
use std::{
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};

type Picture = Result<Frame, EditorError>;

#[derive(Default)]
pub(super) struct ArtworkPreview {
    picture_target_generation: u64,
    work: Option<(u64, mpsc::Receiver<anyhow::Result<Frame>>)>,
    submitted: u64,
    completed: Option<(u64, Picture)>,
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
                ..Self::default()
            };
        }
        if let Some((sequence, receiver)) = self.work.take() {
            let result = match receiver.try_recv() {
                Ok(result) => result.map_err(EditorError::operation),
                Err(mpsc::TryRecvError::Empty) => {
                    self.work = Some((sequence, receiver));
                    return;
                }
                Err(mpsc::TryRecvError::Disconnected) => Err(EditorError::new(
                    "noPreview",
                    "the render worker closed the preview",
                )),
            };
            self.completed = Some((sequence, result));
        }
        if sequence <= self.submitted {
            return;
        }
        match viewer.request_artwork_preview(Arc::clone(patch), frame) {
            Ok(Some(receiver)) => {
                self.work = Some((sequence, receiver));
                self.submitted = sequence;
            }
            Ok(None) => {}
            Err(error) => {
                self.completed = Some((sequence, Err(EditorError::operation(error))));
                self.submitted = sequence;
            }
        }
    }

    pub(super) fn after(
        &self,
        after: u64,
        latest: u64,
    ) -> Option<Result<(u64, Frame), EditorError>> {
        let (sequence, picture) = self.completed.as_ref()?;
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

    #[doc(hidden)]
    pub fn take_editor_preview(
        &mut self,
        revision: u64,
        frame: u32,
        gesture: u64,
        after: u64,
    ) -> Option<Result<(u64, Frame), EditorError>> {
        let latest = self.preview_sequence(revision, frame, gesture)?;
        let preview = if let Some(held) = self.text_edit.as_mut() {
            held.poll_preview(&self.viewer);
            held.preview()
        } else {
            let held = self.transform.as_mut()?;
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
            if let Some(result) = self.take_editor_preview(revision, frame, gesture, sequence - 1) {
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
