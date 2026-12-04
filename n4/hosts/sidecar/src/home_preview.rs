//! Preview recent-project covers with one native renderer per home window.
use super::{reject, reply};
use anyhow::{Context, Result, ensure};
use n4_engine::{
    FrameRate,
    render_runtime::{
        RenderBackend, RenderInstance, RenderOutcome, RenderRequest, RenderSession, RenderSnapshot,
        RenderSource, RenderStream, SampleTime,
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
        project: PathBuf,
    },
    Render {
        handle: u64,
        frame: u32,
        bounds: [u32; 2],
        #[serde(default)]
        preview: bool,
    },
    Cancel {
        request: u64,
    },
}

struct Cover {
    snapshot: RenderSnapshot,
    stream: RenderStream,
    session: RenderSession,
}

struct Service {
    pending: HashMap<u64, (u32, RenderRequest)>,
    covers: HashMap<u64, Cover>,
    renderer: RenderInstance,
    pixels: SyncSender<Arc<Vec<u8>>>,
}

pub(super) fn run(
    pixels: SyncSender<Arc<Vec<u8>>>,
    input: Receiver<io::Result<String>>,
) -> Result<()> {
    let mut service = Service {
        pending: HashMap::new(),
        covers: HashMap::new(),
        renderer: RenderInstance::new(RenderBackend::Auto, 8)?,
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
            Command::Open { project } => self.open(id, &project),
            Command::Render {
                handle,
                frame,
                bounds,
                preview,
            } => {
                ensure!(
                    !self.pending.contains_key(&id),
                    "render ID is already in use"
                );
                let cover = self.covers.get(&handle).context("unknown preview handle")?;
                let sample = SampleTime::Frame(frame);
                let request = if preview {
                    cover.stream.submit(&cover.snapshot, sample, bounds)?
                } else {
                    cover.session.submit(&cover.snapshot, sample, bounds)?
                };
                self.pending.insert(id, (frame, request));
                Ok(())
            }
            Command::Cancel { request } => {
                if let Some((_, request)) = self.pending.get(&request) {
                    request.cancel();
                }
                reply(id, json!({}))
            }
        }
    }

    fn open(&mut self, handle: u64, project: &Path) -> Result<()> {
        ensure!(
            !self.covers.contains_key(&handle),
            "preview handle is already in use"
        );
        let root = match fs::metadata(project) {
            Ok(entry) if entry.is_dir() => project,
            Ok(entry) if entry.is_file() => project
                .parent()
                .context("project needs a parent directory")?,
            Ok(_) => return reply(handle, json!({"available":false})),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return reply(handle, json!({"available":false}));
            }
            Err(error) => return Err(error).context("inspect recent project"),
        };
        let source = root.join("thumbnail.nothing");
        if !source.try_exists()? {
            return reply(handle, json!({"available":false}));
        }

        // A standalone cover uses the project directory's font bindings and
        // opens only its own dependencies. Its main timeline can be offline.
        let session = self.renderer.open_session()?;
        let snapshot = session.open_snapshot(&source, 0, RenderSource::Project)?;
        let FrameRate(numerator, denominator) = snapshot.frame_rate();
        let frames = snapshot.frame_count()?;
        let stream = session.open_stream()?;
        self.covers.insert(
            handle,
            Cover {
                snapshot,
                stream,
                session,
            },
        );
        reply(
            handle,
            json!({"available":true,"handle":handle,"fps":[numerator,denominator],"frames":frames}),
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
                    reply(
                        id,
                        json!({"frame":frame,"width":width,"height":height,"bytes":bytes}),
                    )?;
                }
                RenderOutcome::Cancelled => reply(id, json!({"cancelled":true}))?,
                RenderOutcome::Failed(error) => reject(id, error)?,
            }
        }
        Ok(())
    }
}
