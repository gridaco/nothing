use super::{RenderWorker, Transport};
use crate::{
    Frame,
    project::{text_patch::TextPreview, transform_patch::TransformPatch},
};
use anyhow::{Result, ensure};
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
    #[cfg(test)]
    Hold {
        entered: mpsc::SyncSender<()>,
        release: mpsc::Receiver<()>,
        exited: mpsc::Sender<()>,
    },
    Preview {
        revision: u64,
        render_revision: u64,
        patch: ArtworkPreview,
        frame: u32,
        result: mpsc::SyncSender<Result<Frame>>,
    },
}

impl Work {
    pub(super) fn run(self, worker: &mut RenderWorker) {
        match self {
            #[cfg(test)]
            Self::Hold {
                entered,
                release,
                exited,
            } => {
                let _ = entered.send(());
                let _ = release.recv_timeout(std::time::Duration::from_secs(5));
                let _ = exited.send(());
            }
            Self::Preview {
                revision,
                render_revision,
                patch,
                frame,
                result,
            } => {
                let preview = || {
                    ensure!(
                        worker.engine.revision() == render_revision,
                        "preview revision changed"
                    );
                    let mut picture = match patch {
                        ArtworkPreview::Transform(patch) => {
                            worker.engine.render_artwork_preview(frame, patch)
                        }
                        ArtworkPreview::Text(preview) => {
                            worker.engine.render_text_preview(frame, preview)
                        }
                    }?;
                    picture.trace.revision = revision;
                    Ok(picture)
                };
                let _ = result.send(preview());
            }
        }
    }
}

impl Transport {
    #[cfg(test)]
    pub(crate) fn hold_for_test(&self) -> Result<(mpsc::Sender<()>, mpsc::Receiver<()>)> {
        let (entered, wait) = mpsc::sync_channel(0);
        let (release, hold) = mpsc::channel();
        let (exited, done) = mpsc::channel();
        {
            let mut state = self.queue.state.lock().unwrap();
            ensure!(
                state.artwork.is_none(),
                "worker already has an artwork request"
            );
            state.artwork = Some(Work::Hold {
                entered,
                release: hold,
                exited,
            });
            self.queue.changed.notify_one();
        }
        wait.recv_timeout(std::time::Duration::from_secs(5))?;
        Ok((release, done))
    }

    fn artwork_available(&self) -> bool {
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
            revision == self.presentation_revision,
            "preview revision changed"
        );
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
            render_revision: self.cache.revision(),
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
}
