use super::{RenderWorker, Transport};
use crate::{Frame, render::ncf::ArtworkPatch, render_snapshot::RasterTarget};
use anyhow::{Result, ensure};
use std::sync::{Arc, mpsc};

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
        patch: Arc<ArtworkPatch>,
        frame: u32,
        target: RasterTarget,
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
                target,
                result,
            } => {
                let mut preview = || {
                    ensure!(
                        worker.engine.revision() == render_revision,
                        "preview revision changed"
                    );
                    let evaluated = worker
                        .engine
                        .render_artwork_preview_at_size(frame, &patch, target);
                    worker.cache.select(worker.engine.render_policy());
                    let mut picture = evaluated?;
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

    pub(crate) fn request_artwork_preview(
        &self,
        revision: u64,
        patch: Arc<ArtworkPatch>,
        frame: u32,
        target: RasterTarget,
    ) -> Result<Option<mpsc::Receiver<Result<Frame>>>> {
        self.check_frame(frame)?;
        ensure!(
            revision == self.presentation_revision,
            "preview revision changed"
        );
        ensure!(
            self.thread
                .as_ref()
                .is_some_and(|worker| !worker.is_finished()),
            "transport unavailable for artwork preview"
        );
        let (result, receive) = mpsc::sync_channel(1);
        let mut state = self.queue.state.lock().unwrap();
        ensure!(
            state.export_progress.is_none(),
            "export already in progress"
        );
        if state.artwork.is_some() {
            return Ok(None);
        }
        state.artwork = Some(Work::Preview {
            revision,
            render_revision: self.cache.revision(),
            patch,
            frame,
            target,
            result,
        });
        if state.finishing {
            state.preview = None;
            self.queue.interrupt(true);
        }
        self.queue.changed.notify_one();
        Ok(Some(receive))
    }
}
