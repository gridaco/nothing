//! Sample explicit standalone scenes with a shared native renderer.
use super::{include_render, policy_name, reject, render_failure, reply};
use anyhow::{Context, Result, ensure};
use nothing_engine::{
    FrameRate,
    render_policy::RenderPolicy,
    render_runtime::{
        RenderBackend, RenderInstance, RenderOutcome, RenderRequest, RenderSession, RenderSnapshot,
        RenderSource, SampleTime,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{Receiver, RecvTimeoutError, SyncSender},
    },
    time::Duration,
};

#[derive(Deserialize)]
struct Request {
    id: u64,
    #[serde(flatten)]
    command: Command,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
enum Command {
    Open {
        scene: PathBuf,
        #[serde(default, rename = "allowShaders")]
        allow_shaders: bool,
    },
    Render {
        handle: u64,
        frame: u32,
        bounds: [u32; 2],
    },
    Cancel {
        request: u64,
    },
    Close {
        handle: u64,
    },
}

struct Scene {
    session: RenderSession,
    snapshot: RenderSnapshot,
}

struct Service {
    pending: HashMap<u64, (u32, RenderRequest)>,
    scenes: HashMap<u64, Scene>,
    renderer: RenderInstance,
    policy: RenderPolicy,
    pixels: SyncSender<Arc<Vec<u8>>>,
}

pub(super) fn run(
    pixels: SyncSender<Arc<Vec<u8>>>,
    input: Receiver<io::Result<String>>,
    policy: RenderPolicy,
) -> Result<()> {
    let mut service = Service {
        pending: HashMap::new(),
        scenes: HashMap::new(),
        renderer: RenderInstance::new_with_policy(RenderBackend::Auto, 8, policy)?,
        policy,
        pixels,
    };
    loop {
        service.poll()?;
        let line = if service.pending.is_empty() {
            match input.recv() {
                Ok(line) => line?,
                Err(_) => return Ok(()),
            }
        } else {
            match input.recv_timeout(Duration::from_millis(2)) {
                Ok(line) => line?,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
        };
        match serde_json::from_str::<Request>(&line) {
            Ok(request) => {
                let id = request.id;
                if let Err(error) = service.command(request) {
                    reject(id, error)?;
                }
            }
            Err(error) => {
                let id = serde_json::from_str::<Value>(&line)
                    .ok()
                    .and_then(|value| value["id"].as_u64())
                    .unwrap_or(0);
                reject(id, error.into())?;
            }
        }
    }
}

impl Service {
    fn command(&mut self, Request { id, command }: Request) -> Result<()> {
        match command {
            Command::Open {
                scene,
                allow_shaders,
            } => self
                .open(id, &scene, allow_shaders)
                .map_err(|error| render_failure(error, "source_open_failed", "capture")),
            Command::Render {
                handle,
                frame,
                bounds,
            } => {
                ensure!(
                    !self.pending.contains_key(&id),
                    "render ID is already in use"
                );
                let scene = self.scenes.get(&handle).context("unknown scene handle")?;
                let request =
                    scene
                        .session
                        .submit(&scene.snapshot, SampleTime::Frame(frame), bounds)?;
                self.pending.insert(id, (frame, request));
                Ok(())
            }
            Command::Cancel { request } => {
                if let Some((_, request)) = self.pending.get(&request) {
                    request.cancel();
                }
                reply(id, json!({}))
            }
            Command::Close { handle } => {
                // Dropping the session cancels its requests. Keep them pending
                // here until poll delivers each terminal reply.
                self.scenes.remove(&handle);
                reply(id, json!({}))
            }
        }
    }

    fn open(&mut self, handle: u64, source: &Path, allow_shaders: bool) -> Result<()> {
        ensure!(
            !self.scenes.contains_key(&handle),
            "scene handle is already in use"
        );
        ensure!(
            source
                .extension()
                .is_some_and(|extension| extension == "nothing")
                && fs::metadata(source)
                    .with_context(|| format!("inspect scene {}", source.display()))?
                    .is_file(),
            "expected a standalone .nothing file"
        );
        let session = self.renderer.open_session()?;
        let snapshot = session.open_snapshot(source, 0, RenderSource::Project, allow_shaders)?;
        let FrameRate(numerator, denominator) = snapshot.frame_rate();
        let frames = snapshot.frame_count()?;
        self.scenes.insert(handle, Scene { session, snapshot });
        reply(
            handle,
            json!({"handle":handle,"fps":[numerator,denominator],"frames":frames,"renderPolicy":policy_name(self.policy)}),
        )
    }

    fn poll(&mut self) -> Result<()> {
        let mut ready = Vec::new();
        for (&id, (frame, request)) in &mut self.pending {
            if let Some(completion) = request.try_take() {
                ready.push((id, *frame, completion.outcome));
            }
        }
        for (id, frame, outcome) in ready {
            self.pending.remove(&id);
            match outcome {
                RenderOutcome::Picture(picture) => {
                    let [width, height] = picture.size;
                    let bytes = picture.rgba.len();
                    self.pixels
                        .send(picture.rgba)
                        .context("binary channel closed")?;
                    let mut fields =
                        json!({"frame":frame,"width":width,"height":height,"bytes":bytes});
                    include_render(&mut fields, Some(picture.render), &picture.diagnostics);
                    reply(id, fields)?;
                }
                RenderOutcome::Cancelled => reply(id, json!({"cancelled":true}))?,
                RenderOutcome::Failed(error) => reject(id, error)?,
            }
        }
        Ok(())
    }
}
