use super::{ComposedFrameCache, Queue, RenderWorker, Transport};
use crate::{
    Frame, Project, RevisionChange,
    project::{text_patch::TextPreview, transform_patch::TransformPatch},
    project_watch::ProjectInputs,
};
use anyhow::{Context, Result, ensure};
use std::sync::mpsc;

pub(crate) enum ArtworkPreview {
    Transform(TransformPatch),
    Text(TextPreview),
}

impl From<TransformPatch> for ArtworkPreview {
    fn from(patch: TransformPatch) -> Self {
        Self::Transform(patch)
    }
}

impl From<TextPreview> for ArtworkPreview {
    fn from(preview: TextPreview) -> Self {
        Self::Text(preview)
    }
}

pub(super) enum Work {
    Preview {
        revision: u64,
        patch: ArtworkPreview,
        frame: u32,
        result: mpsc::SyncSender<Result<Frame>>,
    },
    Commit {
        project: Project,
        inputs: ProjectInputs,
        change: RevisionChange,
        frame: u32,
        result: mpsc::SyncSender<Result<(Frame, ComposedFrameCache)>>,
    },
}

impl Work {
    pub(super) fn run(self, worker: &mut RenderWorker, queue: &Queue<Frame>, traces: bool) {
        match self {
            Self::Preview {
                revision,
                patch,
                frame,
                result,
            } => {
                let preview = || {
                    ensure!(
                        worker.engine.revision() == revision,
                        "preview revision changed"
                    );
                    match patch {
                        ArtworkPreview::Transform(patch) => {
                            worker.engine.render_artwork_preview(frame, patch)
                        }
                        ArtworkPreview::Text(preview) => {
                            worker.engine.render_text_preview(frame, preview)
                        }
                    }
                };
                let _ = result.send(preview());
            }
            Self::Commit {
                project,
                inputs,
                change,
                frame,
                result,
            } => {
                let commit = || {
                    ensure!(
                        worker.engine.revision() == change.from_revision,
                        "artwork candidate revision changed"
                    );
                    let mut picture = worker.engine.render_artwork_candidate(frame, &project)?;
                    let cache = ComposedFrameCache::new(change.to_revision);
                    picture.trace.revision = change.to_revision;
                    cache.remember_validated(&picture);
                    cache.inherit(&worker.cache, &change)?;
                    inputs.check()?;

                    // No rejected candidate can alter the accepted project, composed cache,
                    // or playback queue. Preparations shared with the view retain content keys.
                    worker.engine.project = project;
                    worker.engine.revision = change.to_revision;
                    worker.cache = cache.clone();
                    let mut state = queue.state.lock().unwrap();
                    state.generation += 1;
                    state.range = 0..0;
                    state.ready.clear();
                    state.finish =
                        (traces && picture.trace.graphics.path_traced_draft > 0).then_some(frame);
                    Ok((picture, cache))
                };
                let _ = result.send(commit());
            }
        }
    }
}

impl Transport {
    pub(crate) fn artwork_available(&self) -> bool {
        self.thread
            .as_ref()
            .is_some_and(|worker| !worker.is_finished())
            && self.queue.state.lock().unwrap().export_progress.is_none()
    }

    pub(crate) fn request_artwork_preview(
        &self,
        revision: u64,
        patch: ArtworkPreview,
        frame: u32,
    ) -> Result<mpsc::Receiver<Result<Frame>>> {
        self.check_frame(frame)?;
        ensure!(
            self.artwork_available(),
            "transport unavailable for artwork preview"
        );
        let (result, receive) = mpsc::sync_channel(1);
        let mut state = self.queue.state.lock().unwrap();
        ensure!(
            state.export_progress.is_none() && state.artwork.is_none(),
            "transport already has an artwork request or export"
        );
        state.artwork = Some(Work::Preview {
            revision,
            patch,
            frame,
            result,
        });
        if state.finishing {
            self.queue.interrupt(true);
        }
        self.queue.changed.notify_one();
        Ok(receive)
    }

    pub(crate) fn accept_artwork(
        &mut self,
        project: Project,
        inputs: ProjectInputs,
        change: RevisionChange,
        frame: u32,
    ) -> Result<Frame> {
        self.check_frame(frame)?;
        ensure!(
            self.artwork_available(),
            "transport unavailable for artwork edit"
        );
        let (result, receive) = mpsc::sync_channel(1);
        {
            let mut state = self.queue.state.lock().unwrap();
            ensure!(
                state.export_progress.is_none(),
                "transport export already in progress"
            );
            state.artwork = Some(Work::Commit {
                project,
                inputs,
                change,
                frame,
                result,
            });
            if state.finishing {
                self.queue.interrupt(true);
            }
            self.queue.changed.notify_one();
        }
        let (picture, cache) = receive
            .recv()
            .context("transport worker stopped during artwork edit")??;
        self.cache = cache;
        Ok(picture)
    }
}
