//! Native frame evaluation shared by the CLI, offline encoder and presentation probe.
pub mod camera;
#[cfg(feature = "host-audio")]
pub mod editor;
pub mod export;
mod font_report;
pub mod graphics;
#[cfg(feature = "host-audio")]
pub mod host;
pub mod inspect;
mod media;
pub use nothing_format::model;
mod plan;
pub mod preview;
mod project;
pub mod project_watch;
pub mod proxy;
mod render;
pub mod render_policy;
pub mod render_runtime;
use render_snapshot::RasterTarget;
mod render_snapshot;
pub mod transport;

#[cfg(test)]
mod film_tests;
#[cfg(test)]
mod shader_tests;

use anyhow::{Context, Result};
use graphics::{Graphic, PaintCache, PreparedAssets, import_meshes};
use media::{
    IndexedVideo,
    assets::{PreparedAnimations, SourceProfiles},
};
use nothing_picture::{Shader, Shared};
use render::gpu::{FrameInputs, Gpu, PrimaryPicture};
use render_policy::{
    GpuArtworkFault, RenderDiagnostic, RenderFailure, RenderFidelity, RenderMetadata, RenderPolicy,
};
use render_runtime::{RenderBackend, RenderPainter};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

pub use font_report::{FontReport, FontUse, MissingFontFamily};
pub use plan::{CameraSelection, FrameRequest, OverlayFrameRequest};
pub use project::{
    AuthoringDocument, Background, FrameRate, GraphicsPlacement, Lane, OccurrenceRanges,
    OutputDamage, Project, ProjectDamage, RevisionChange, Shot, TimelineChange, init_project, lane,
    read_timeline_name, rename_timeline,
};
#[cfg(feature = "host-audio")]
#[doc(hidden)]
pub use render::interface;
pub use render::ncf::{TextCluster, TextMeasurement, measure_text, measure_text_for_entry};
pub use render::path_trace::FinalCancel;

pub(crate) const MAX_SURFACE_DIMENSION: u32 = 8192;

pub struct Engine {
    project: Project,
    revision: u64,
    worker: u64,
    gpu: Gpu,
    render_selection: RenderSelection,
    sources: SourceProfiles,
    reader: media::VideoReader,
    graphics: PaintCache,
    path_tracer: render::path_trace::PathTracer,
}

#[derive(Clone, Debug, Serialize)]
pub struct RenderTrace {
    pub revision: u64,
    /// Process-local identity of the engine producing this frame or refreshing its trace.
    pub worker: u64,
    /// Frame request resolution, decode, and other setup before composition.
    pub setup_us: u64,
    /// Composition including GPU submission and readback.
    pub compose_us: u64,
    /// Preparation of a value-only authored candidate before the parked render.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artwork_candidate_us: Option<u64>,
    pub request: FrameRequest,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy: Option<PathBuf>,
    pub reused_decode: bool,
    /// This presentation came from the interactive composed-picture cache.
    pub reused_composite: bool,
    pub graphics: graphics::PaintStats,
}

#[derive(Clone)]
pub struct Frame {
    pub size: [u32; 2],
    pub rgba: Arc<Vec<u8>>,
    pub trace: RenderTrace,
    pub diagnostics: Vec<RenderDiagnostic>,
    pub render: RenderMetadata,
}

#[derive(Clone)]
struct RenderSelection {
    backend: RenderBackend,
    policy: RenderPolicy,
    recovery: Option<RenderDiagnostic>,
    recovered_during_prepare: bool,
    device_generation: u64,
    /// The shaders that the graphics card may have given up on, if the last try
    /// to paint a picture was lost with it.
    suspects: Vec<Shared<Shader>>,
}

#[derive(Default)]
struct PictureRecovery {
    spent: bool,
    device_notice: Option<RenderDiagnostic>,
}

impl PictureRecovery {
    fn attach(&self, mut frame: Frame) -> Frame {
        if let Some(notice) = &self.device_notice {
            frame.diagnostics.push(notice.clone());
        }
        frame
    }
}

impl RenderSelection {
    fn open(backend: RenderBackend, policy: RenderPolicy) -> Result<(Self, Gpu)> {
        Self::open_with(backend, policy, Gpu::new_for_backend)
    }

    fn open_with(
        backend: RenderBackend,
        policy: RenderPolicy,
        mut open_device: impl FnMut(RenderBackend) -> Result<Gpu>,
    ) -> Result<(Self, Gpu)> {
        let mut selection = Self {
            backend,
            policy,
            recovery: None,
            recovered_during_prepare: false,
            device_generation: 0,
            suspects: Vec::new(),
        };
        let gpu = match open_device(backend) {
            Ok(gpu) => gpu,
            Err(error)
                if error.is::<render_policy::DeviceLost>()
                    && !render_runtime::retry_cancelled() =>
            {
                let mut notice =
                    RenderDiagnostic::new("render_device_lost", "prepare", format!("{error:#}"));
                let gpu = open_device(backend).map_err(|e| recovery_failure(&notice, e))?;
                notice.recovery = Some("device_recreated".into());
                selection.recovery = Some(notice);
                selection.recovered_during_prepare = true;
                gpu
            }
            Err(error) => {
                let code = if error.is::<render_policy::DeviceLost>() {
                    "render_device_lost"
                } else {
                    "render_prepare_failed"
                };
                return Err(render_policy::into_failure(error, code, "prepare"));
            }
        };
        Ok((selection, gpu))
    }
}

fn next_worker_id() -> u64 {
    static NEXT_WORKER: AtomicU64 = AtomicU64::new(1);
    NEXT_WORKER.fetch_add(1, Ordering::Relaxed)
}

impl Engine {
    pub fn new(project: Project) -> Result<Self> {
        Self::new_with_policy(project, RenderPolicy::default())
    }

    pub fn new_with_policy(project: Project, policy: RenderPolicy) -> Result<Self> {
        Self::new_with_index(project, None, policy)
    }

    /// `index` is a movie of the film that was read already.
    fn new_with_index(
        project: Project,
        index: Option<&Arc<IndexedVideo>>,
        policy: RenderPolicy,
    ) -> Result<Self> {
        project.validate()?;
        let assets = PreparedAssets::open(&project, index)?;
        Self::new_with_assets(project, &assets, policy)
    }

    fn new_with_assets(
        project: Project,
        assets: &PreparedAssets,
        policy: RenderPolicy,
    ) -> Result<Self> {
        let sources = assets.animations.profiles(&project, &assets.profiles)?;
        Self::new_with_sources(project, assets, sources, policy)
    }

    /// `sources` are the movies of all frames that this will be asked for.
    fn new_with_sources(
        project: Project,
        assets: &PreparedAssets,
        sources: SourceProfiles,
        policy: RenderPolicy,
    ) -> Result<Self> {
        let (render_selection, gpu) = RenderSelection::open(RenderBackend::Auto, policy)?;
        Ok(Self {
            project,
            revision: 0,
            worker: next_worker_id(),
            gpu,
            render_selection,
            sources,
            reader: Default::default(),
            graphics: PaintCache::new(assets),
            path_tracer: Default::default(),
        })
    }

    pub fn render_policy(&self) -> RenderPolicy {
        self.render_selection.policy
    }

    pub fn fork_with_policy(&self, policy: RenderPolicy) -> Result<Self> {
        let (render_selection, gpu) = RenderSelection::open(self.render_selection.backend, policy)?;
        Ok(Self {
            project: self.project.clone(),
            revision: self.revision,
            worker: next_worker_id(),
            gpu,
            render_selection,
            sources: self.sources.clone(),
            reader: Default::default(),
            graphics: self.graphics.pinned_copy(),
            path_tracer: Default::default(),
        })
    }

    pub fn adapter_name(&self) -> &str {
        self.gpu.adapter_name()
    }

    /// A read-only device allocation counter for an external performance sampler.
    /// Returns None on backends that do not expose resident allocation sizes.
    pub fn gpu_allocation_probe(&self) -> impl Fn() -> Option<u64> + Send + 'static {
        self.gpu.allocation_probe()
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Prepare changed source indices before installing an edit. Unchanged decoders
    /// can survive an edit at a parked frame.
    pub fn replace_project(&mut self, next: Project) -> Result<()> {
        self.replace_project_with_index(next, None)
    }

    fn replace_project_with_index(
        &mut self,
        next: Project,
        index: Option<&Arc<IndexedVideo>>,
    ) -> Result<()> {
        next.validate()?;
        if self.project == next && index.is_none() {
            return Ok(());
        }
        let meshes = import_meshes(&next, &self.graphics.meshes, |_| Ok(()))?;
        let same_profile = next.size == self.project.size && next.fps == self.project.fps;
        if index.is_some() || !same_profile || self.project.shots != next.shots {
            let animations = PreparedAnimations::prepare_with_index(
                &next,
                |_| Some(&self.graphics.animations),
                index.map(Arc::as_ref),
            )?;
            let mut known = SourceProfiles::new();
            if same_profile {
                known.clone_from(&self.sources);
            }
            if let Some(index) = index {
                known.retain(|(path, _), _| path != index.path());
                known.insert(index.profile_key(), Arc::clone(index));
            }
            self.sources = animations.profiles(&next, &known)?;
            self.graphics.animations = animations;
            if same_profile {
                self.reader.retain_sources(|key| {
                    self.sources.values().any(|index| index.has_identity(key))
                });
            } else {
                self.reader = Default::default();
            }
        }
        if self.project.allow_shaders != next.allow_shaders {
            // Some of them may show what a shader painted.
            self.graphics.live_surfaces.clear();
        }
        self.graphics.replace_meshes(&next, meshes);
        self.project = next;
        self.revision += 1;
        Ok(())
    }

    /// Render a picture now. A path-traced scene is shown from its finished Final when one
    /// exists, and otherwise as a rasterized Draft; `trace.graphics.path_traced_draft` counts
    /// those, so a presenter can label the picture.
    pub fn render(&mut self, frame: u32) -> Result<Frame> {
        self.render_at_size(frame, RasterTarget::native(self.project.size))
    }

    /// Render a picture that is shown while something moves. Its scenes are painted in
    /// fewer passes, and its fidelity is [`RenderFidelity::Draft`] if it shows any.
    pub fn render_draft(&mut self, frame: u32) -> Result<Frame> {
        let target = RasterTarget::native(self.project.size);
        self.render_at_size(frame, target.with_draft(true))
    }

    pub(crate) fn render_at_size(&mut self, frame: u32, target: RasterTarget) -> Result<Frame> {
        self.graphics.finals.take_pending();
        self.render_view_at(frame, None, None, None, target)
    }

    #[cfg(feature = "host-audio")]
    fn render_artwork_preview_at_size(
        &mut self,
        frame: u32,
        patch: &render::ncf::ArtworkPatch,
        target: RasterTarget,
    ) -> Result<Frame> {
        // Derived lookups use their content identities. Requests to trace speculative
        // scenes are private and must never appear in the accepted project's Final queue.
        let accepted = self.graphics.finals.take_pending();
        let device_generation = self.render_selection.device_generation;
        let result = self.render_view_at(frame, None, Some(patch), None, target);
        if result.is_err() {
            // Their GPU draws are recorded with the frame. An abandoned command
            // buffer can leave a retained material texture without its pixels.
            self.graphics.live_surfaces.clear();
        }
        self.graphics.finals.take_pending();
        if device_generation == self.render_selection.device_generation && !self.gpu.is_lost() {
            for request in accepted {
                self.graphics.finals.want(request);
            }
        }
        result
    }

    /// Why this build cannot finish a path-traced scene, or `None` when it can.
    pub fn path_trace_unavailable() -> Option<&'static str> {
        render::path_trace::unavailable()
    }

    /// Keep finished path-traced pictures in a directory, so they outlive this engine.
    /// Nothing is ever deleted from a directory named this way.
    pub fn persist_finals(&mut self, directory: PathBuf) -> Result<()> {
        self.graphics.finals.persist_in(directory, None)
    }

    /// Keep them in the user's cache, shared by every project and host on this machine. Keys
    /// describe content, so a copy of a project finds the same pictures. `NOTHING_FINAL_STORE` names
    /// another directory. The cache holds 20 GB, or `NOTHING_FINAL_STORE_GB`; beyond that the
    /// pictures used longest ago are deleted and would be traced again.
    pub fn persist_finals_in_user_cache(&mut self) -> Result<()> {
        let directory = match std::env::var_os("NOTHING_FINAL_STORE") {
            Some(directory) => PathBuf::from(directory),
            None => PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?)
                .join("Library/Caches/n4/final"),
        };
        let gigabytes = match std::env::var("NOTHING_FINAL_STORE_GB") {
            Ok(value) => value
                .parse::<u64>()
                .ok()
                .filter(|&g| g > 0)
                .context("NOTHING_FINAL_STORE_GB is a whole number of gigabytes above zero")?,
            Err(_) => 20,
        };
        self.graphics
            .finals
            .persist_in(directory, Some(gigabytes << 30))
    }

    /// A handle that interrupts `render_final` from another thread.
    pub fn final_cancel(&self) -> FinalCancel {
        self.path_tracer.canceller()
    }

    /// Render a picture whose path-traced scenes are all Final, tracing any that are missing
    /// with the recipe authored on the scene. The result does not depend on what was rendered
    /// before. Returns the picture and the number of scenes traced by this call.
    pub fn render_final(&mut self, frame: u32) -> Result<(Frame, u32)> {
        self.trace_frame(frame, None)
            .map_err(|error| render_policy::into_failure(error, "render_final_failed", "final"))
    }

    fn trace_frame(
        &mut self,
        frame: u32,
        publish: Option<&mut dyn FnMut(Frame)>,
    ) -> Result<(Frame, u32)> {
        self.trace_frame_at_size(frame, RasterTarget::native(self.project.size), publish)
    }

    fn trace_frame_at_size(
        &mut self,
        frame: u32,
        target: RasterTarget,
        mut publish: Option<&mut dyn FnMut(Frame)>,
    ) -> Result<(Frame, u32)> {
        let mut traced = 0;
        let mut recovery = PictureRecovery::default();
        // A traced scene can sit behind another one only a few levels deep.
        for _ in 0..4 {
            self.graphics.finals.take_pending();
            let picture =
                self.render_view_with_recovery(frame, None, None, None, target, &mut recovery)?;
            let pending = self.graphics.finals.take_pending();
            if pending.is_empty() {
                anyhow::ensure!(
                    picture.render.fidelity != RenderFidelity::Draft,
                    "required Final remained a Draft at frame {frame}"
                );
                return Ok((picture, traced));
            }
            let device_generation = self.render_selection.device_generation;
            for request in pending {
                let mut artwork = Vec::with_capacity(request.models.len());
                for model in &request.models {
                    let mut pixels = Vec::with_capacity(model.surfaces.len());
                    for surface in &model.surfaces {
                        pixels.push(self.gpu.read_texture(&surface.texture)?);
                    }
                    artwork.push(pixels);
                }
                let finished = if let Some(publish) = publish.as_deref_mut() {
                    // The callback recomposites on this engine's thread while Cycles samples
                    // on its device thread. Keep the active tracer and its cancellation handle.
                    let mut tracer = std::mem::take(&mut self.path_tracer);
                    let meshes = self.graphics.meshes.clone();
                    let result = tracer.render(
                        &request,
                        &meshes,
                        artwork,
                        Some(&mut |rgba| {
                            self.graphics.progressive = Some(graphics::ProgressivePicture {
                                key: request.key,
                                size: request.size,
                                rgba,
                            });
                            let preview = self.render_view_with_recovery(
                                frame,
                                None,
                                None,
                                None,
                                target,
                                &mut recovery,
                            );
                            self.graphics.progressive = None;
                            self.graphics.finals.take_pending();
                            if let Ok(preview) = preview
                                && preview.trace.graphics.path_traced_preview > 0
                            {
                                publish(preview);
                            }
                        }),
                    );
                    self.path_tracer = tracer;
                    result
                } else {
                    self.path_tracer
                        .render(&request, &self.graphics.meshes, artwork, None)
                }
                .context("path-traced Final")?;
                self.graphics.finals.insert(request.key, finished)?;
                traced += 1;
                if self.render_selection.device_generation != device_generation {
                    // Any remaining requests still hold textures from the old device.
                    break;
                }
            }
        }
        anyhow::bail!("path-traced scenes did not settle at frame {frame}")
    }

    /// Reconstruct trace metadata for a picture whose pixels survived a revision.
    fn resolved_request(&self, frame: u32) -> Result<FrameRequest> {
        let mut request = self.project.request(frame)?;
        resolve_source(&self.sources, self.project.size, &mut request, None)?;
        Ok(request)
    }

    fn render_view_at(
        &mut self,
        frame: u32,
        view: Option<&Project>,
        pose: Option<&render::ncf::ArtworkPatch>,
        fraction: Option<(u32, u32)>,
        target: RasterTarget,
    ) -> Result<Frame> {
        self.render_view_with_recovery(
            frame,
            view,
            pose,
            fraction,
            target,
            &mut PictureRecovery::default(),
        )
    }

    fn render_view_with_recovery(
        &mut self,
        frame: u32,
        view: Option<&Project>,
        pose: Option<&render::ncf::ArtworkPatch>,
        fraction: Option<(u32, u32)>,
        target: RasterTarget,
        recovery: &mut PictureRecovery,
    ) -> Result<Frame> {
        recovery.spent |= std::mem::take(&mut self.render_selection.recovered_during_prepare);
        let evaluated = self.render_attempt(frame, view, pose, fraction, target);
        match evaluated {
            Ok(frame) => Ok(recovery.attach(frame)),
            Err(error) => {
                let lost = error.is::<render_policy::DeviceLost>();
                if !lost || recovery.spent || render_runtime::retry_cancelled() {
                    let code = if lost {
                        "render_device_lost"
                    } else if error.is::<GpuArtworkFault>() {
                        "gpu_artwork_failed"
                    } else {
                        "render_failed"
                    };
                    return Err(render_policy::into_failure(error, code, "render"));
                }

                let mut notice =
                    RenderDiagnostic::new("render_device_lost", "render", format!("{error:#}"));
                recovery.spent = true;
                let gpu = Gpu::new_for_backend(self.render_selection.backend)
                    .map_err(|e| recovery_failure(&notice, e))?;
                if render_runtime::retry_cancelled() {
                    return Err(render_policy::into_failure(error, &notice.code, "render"));
                }
                self.gpu = gpu;
                self.render_selection.device_generation += 1;
                let frame = self
                    .render_attempt(frame, view, pose, fraction, target)
                    .map_err(|e| recovery_failure(&notice, e))?;
                notice.recovery = Some("device_recreated".into());
                recovery.device_notice = Some(notice);
                Ok(recovery.attach(frame))
            }
        }
    }

    /// What the graphics card says went wrong since this was asked the last
    /// time. Then nothing that lies on it is used again.
    fn take_trouble(&mut self) -> Option<anyhow::Error> {
        let trouble = self.gpu.take_trouble()?;
        self.device_dirty();
        Some(trouble)
    }

    /// A try to paint a picture is over. If this one and the one before it were
    /// lost, the shaders that can be the reason both times are left alone from
    /// now on: each time costs every program on the computer its graphics.
    fn judge_shaders(&mut self, trouble: Option<&anyhow::Error>) {
        let lost = trouble.and_then(|error| error.downcast_ref::<render_policy::DeviceLost>());
        let suspects = lost.map_or_else(Vec::new, |lost| lost.shaders.clone());
        let before = std::mem::replace(&mut self.render_selection.suspects, suspects);
        for shader in &self.render_selection.suspects {
            if before.contains(shader) {
                nothing_paint_wgpu::look::give_up(shader.clone());
            }
        }
    }

    fn device_dirty(&mut self) {
        self.graphics.finals.take_pending();
        self.graphics.clear_device_resources();
    }

    fn render_attempt(
        &mut self,
        frame: u32,
        view: Option<&Project>,
        pose: Option<&render::ncf::ArtworkPatch>,
        fraction: Option<(u32, u32)>,
        target: RasterTarget,
    ) -> Result<Frame> {
        if let Some(trouble) = self.take_trouble()
            && self.gpu.is_lost()
        {
            return Err(trouble);
        }
        #[cfg(test)]
        if RENDER_TEST_ARTWORK_FAILURE.get() == Some(frame) {
            RENDER_TEST_ARTWORK_FAILURE.set(None);
            self.gpu.ask_too_much();
        }
        let (result, mut diagnostics) = render_policy::capture(|| {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.render_view_once(frame, view, pose, fraction, target)
            }));
            result.unwrap_or_else(|_| {
                self.device_dirty();
                Err(RenderFailure(vec![RenderDiagnostic::new(
                    "render_panicked",
                    "render",
                    "render evaluator panicked",
                )])
                .into())
            })
        });
        let trouble = self.take_trouble();
        self.judge_shaders(trouble.as_ref());
        if let Some(trouble) = trouble {
            // Whatever else went wrong says nothing about the picture.
            return Err(trouble);
        }
        let mut frame = result?;
        if self.render_selection.policy == RenderPolicy::Strict {
            let failures = diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.code != render_policy::SOURCE_COLOR_ASSUMED)
                .cloned()
                .map(|mut diagnostic| {
                    diagnostic.recovery = None;
                    diagnostic
                })
                .collect::<Vec<_>>();
            if !failures.is_empty() {
                return Err(RenderFailure(failures).into());
            }
        }
        if let Some(notice) = &self.render_selection.recovery {
            diagnostics.insert(0, notice.clone());
        }
        frame.diagnostics = diagnostics;
        Ok(frame)
    }

    fn render_view_once(
        &mut self,
        frame: u32,
        view: Option<&Project>,
        pose: Option<&render::ncf::ArtworkPatch>,
        fraction: Option<(u32, u32)>,
        target: RasterTarget,
    ) -> Result<Frame> {
        let began = std::time::Instant::now();
        let project = view.unwrap_or(&self.project);
        let mut request = project.request(frame)?;
        let (shot, clock) = project.shot_at(frame)?;
        let source = resolve_source(&self.sources, project.size, &mut request, fraction)?;
        self.reader.begin_frame(source.map(|(movie, _)| movie));
        let (picture, reused_decode) = match source {
            Some((movie, ordinal)) => {
                let (picture, reused) = self.reader.read(movie, ordinal)?;
                (Some(picture), reused)
            }
            None => (None, false),
        };
        let fills_output = shot
            .graphic
            .as_ref()
            .and_then(Graphic::as_scene)
            .is_some_and(|layer| layer.standalone);
        let inputs = FrameInputs {
            size: project.size,
            primary: match (&picture, &shot.background) {
                (Some(picture), None) => PrimaryPicture::Decoded(picture),
                (None, Some(_)) if fills_output => PrimaryPicture::Transparent,
                (None, Some(background)) => PrimaryPicture::Background(background),
                _ => anyhow::bail!("expected exactly one primary picture"),
            },
            graphic: shot.graphic.as_ref(),
            clock,
            camera: shot.camera_at(clock),
            overlays: project
                .active_overlays(frame)
                .map(|(_, overlay, clock)| (&overlay.scene, clock))
                .collect(),
            exposure: project.exposure,
            fraction,
            raster: target,
            edit: pose,
            shaders: project.allow_shaders,
        };
        let composition = std::time::Instant::now();
        let (rgba, graphics) = self.gpu.compose(&inputs, &mut self.graphics)?;
        Ok(Frame {
            size: target.size,
            rgba: Arc::new(rgba),
            diagnostics: Vec::new(),
            render: RenderMetadata {
                painter: Some(RenderPainter::Gpu),
                fidelity: if graphics.shows_draft() {
                    RenderFidelity::Draft
                } else if graphics.path_traced_final > 0 {
                    RenderFidelity::Final
                } else {
                    RenderFidelity::Raster
                },
            },
            trace: RenderTrace {
                revision: self.revision,
                worker: self.worker,
                setup_us: composition.duration_since(began).as_micros() as u64,
                compose_us: composition.elapsed().as_micros() as u64,
                artwork_candidate_us: None,
                request,
                proxy: None,
                reused_decode,
                reused_composite: false,
                graphics,
            },
        })
    }
}

fn recovery_failure(initial: &RenderDiagnostic, recovery: anyhow::Error) -> anyhow::Error {
    let failure = render_policy::into_failure(recovery, "render_recovery_failed", "render");
    let mut diagnostics = vec![initial.clone()];
    diagnostics.extend(render_policy::diagnostics(&failure));
    RenderFailure(diagnostics).into()
}

/// The movie of a frame and which of its pictures that frame shows, without
/// decoding it. The request names that one from now on: a movie can hold a
/// picture for longer than a frame of the film.
fn resolve_source<'a>(
    sources: &'a SourceProfiles,
    size: [u32; 2],
    request: &mut FrameRequest,
    fraction: Option<(u32, u32)>,
) -> Result<Option<(&'a IndexedVideo, u32)>> {
    let Some(path) = &request.source else {
        return Ok(None);
    };
    let movie = sources
        .get(&(path.clone(), size))
        .context("missing validated source")?;
    let tick = request
        .source_frame
        .context("missing primary source tick")?;
    let ordinal = match fraction {
        Some(part) => movie.resolve_fraction(tick, part)?,
        None => movie.resolve(tick)?,
    };
    request.source_frame = Some(ordinal);
    Ok(Some((movie, ordinal)))
}

/// Fallibly allocate a zeroed buffer with a bulk clear, also in debug builds.
pub(crate) fn zeroed_bytes(len: usize) -> Result<Vec<u8>, std::collections::TryReserveError> {
    let mut pixels = Vec::<u8>::new();
    pixels.try_reserve_exact(len)?;
    // SAFETY: the reservation provides len writable bytes; zero initializes every u8
    // before the vector's length is published or any caller can read the surface.
    unsafe {
        pixels.as_mut_ptr().write_bytes(0, len);
        pixels.set_len(len);
    }
    Ok(pixels)
}

#[cfg(test)]
thread_local! {
    static RENDER_TEST_ARTWORK_FAILURE: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
    /// So many pictures from now on are lost, and nobody knows on what pass.
    static RENDER_TEST_READBACK_LOSSES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// What the next frame says about a shader that didn't come to an end.
    static RENDER_TEST_ENDLESS_SHADER: std::cell::Cell<Option<(String, nothing_paint_wgpu::Mistake)>> = const { std::cell::Cell::new(None) };
    /// Each picture from now on takes the last of these names for a pass that
    /// waits for something that never comes.
    #[cfg(target_os = "macos")]
    static RENDER_TEST_STALLS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(all(test, target_os = "macos"))]
mod render_policy_tests {
    use super::*;
    use crate::render_snapshot::SourceSnapshot;

    fn options(path: &std::path::Path, policy: RenderPolicy) -> Result<Engine> {
        SourceSnapshot::open(path, &render_snapshot::SnapshotSource::Project)?
            .prepare_with_policy(RenderBackend::Metal, policy)
    }

    #[test]
    fn prepare_opens_a_lost_device_once_more() -> Result<()> {
        // How often the device is lost, how often it was opened, and the codes
        // of the failure.
        for (losses, opened, codes) in [
            (0, 1, None),
            (1, 2, None),
            (2, 2, Some(["render_device_lost", "render_recovery_failed"])),
        ] {
            let mut attempts = 0;
            let result =
                RenderSelection::open_with(RenderBackend::Metal, RenderPolicy::Strict, |backend| {
                    attempts += 1;
                    if attempts <= losses {
                        Err(render_policy::DeviceLost::new("gone").into())
                    } else {
                        Gpu::new_for_backend(backend)
                    }
                });
            assert_eq!(attempts, opened);
            match (result, codes) {
                (Ok((selection, _)), None) => {
                    let action = selection.recovery.and_then(|notice| notice.recovery);
                    assert_eq!(
                        action.as_deref(),
                        (losses == 1).then_some("device_recreated")
                    );
                }
                (Err(error), Some(codes)) => {
                    let diagnostics = render_policy::diagnostics(&error);
                    assert_eq!([&diagnostics[0].code, &diagnostics[1].code], codes);
                }
                _ => panic!("{losses} losses"),
            }
        }

        let mut attempts = 0;
        let error =
            RenderSelection::open_with(RenderBackend::Metal, RenderPolicy::BestEffort, |_| {
                attempts += 1;
                anyhow::bail!("no such device")
            })
            .err()
            .context("another failure was tried again")?;
        assert_eq!(attempts, 1);
        let diagnostic = &render_policy::diagnostics(&error)[0];
        assert_eq!(diagnostic.code, "render_prepare_failed");
        assert_eq!(diagnostic.message, "no such device");
        Ok(())
    }

    #[test]
    fn a_picture_that_cannot_be_painted_fails_and_the_next_one_paints() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("sample.nothing");
        std::fs::write(
            &path,
            r##"<scene width="64" height="36" background="#880044FF"/>"##,
        )?;
        for policy in [RenderPolicy::BestEffort, RenderPolicy::Strict] {
            let mut evaluator = options(&path, policy)?;
            RENDER_TEST_ARTWORK_FAILURE.set(Some(0));
            let error = evaluator.render(0).err().context("a failure was hidden")?;
            let diagnostics = render_policy::diagnostics(&error);
            assert_eq!(diagnostics.len(), 1);
            assert_eq!(diagnostics[0].code, "gpu_artwork_failed");
            let refused = "the graphics card refused: In Device::create_texture";
            assert!(diagnostics[0].message.starts_with(refused));
            assert_eq!(diagnostics[0].recovery, None);
            let next = evaluator.render(0)?;
            assert!(next.diagnostics.is_empty());
            assert_eq!(next.render.painter, Some(RenderPainter::Gpu));
            assert_eq!(evaluator.render_selection.device_generation, 0);
        }
        Ok(())
    }

    #[test]
    fn a_scene_with_too_much_on_it_says_which_one_it_is() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("crowded.nothing");
        // Each of them reads farther out than the one around it.
        let blur = r#"<group><filter><blur sigma="1000000000"/></filter>"#;
        let [open, close] = [blur, "</group>"].map(|one| one.repeat(200));
        let shape = r##"<shape><path d="M0 0H64V36Z"/><fill><paint><solid color="#FF0000FF"/></paint></fill></shape>"##;
        std::fs::write(
            &path,
            format!(r#"<scene width="64" height="36">{open}{shape}{close}</scene>"#),
        )?;
        let mut evaluator = options(&path, RenderPolicy::BestEffort)?;
        let error = evaluator.render(0).err().context("a failure was hidden")?;
        let diagnostics = render_policy::diagnostics(&error);
        assert_eq!(diagnostics[0].code, "gpu_artwork_failed");
        let message = &diagnostics[0].message;
        let reason = "crowded.nothing: a picture of 64 x 36 pixels with too much on it";
        assert!(message.ends_with(reason), "{message}");
        Ok(())
    }

    #[test]
    fn a_lost_device_is_replaced_once_and_paints_the_same_pixels() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("sample.nothing");
        std::fs::write(
            &path,
            r##"<scene width="64" height="36" background="#880044FF"/>"##,
        )?;
        let mut evaluator = options(&path, RenderPolicy::BestEffort)?;
        evaluator.revision = 17;
        let target = RasterTarget::resolve(
            evaluator.project(),
            render_runtime::RenderSize::Fit([24, 24]),
        )?;
        RENDER_TEST_READBACK_LOSSES.set(1);
        let recovered = evaluator.render_at_size(0, target)?;
        let again = evaluator.render_at_size(0, target)?;
        assert_eq!(recovered.size, [24, 14]);
        assert_eq!(recovered.rgba, again.rgba);
        assert_eq!(recovered.trace.revision, 17);
        assert_eq!(
            recovered.diagnostics[0].recovery.as_deref(),
            Some("device_recreated")
        );
        // Only the picture that was painted twice says so.
        assert!(again.diagnostics.is_empty());

        let mut cancelled = options(&path, RenderPolicy::BestEffort)?;
        RENDER_TEST_READBACK_LOSSES.set(1);
        let flag = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let error =
            render_runtime::with_retry_cancelled(flag, || cancelled.render_at_size(0, target))
                .err()
                .context("cancelled picture performed recovery")?;
        assert_eq!(
            render_policy::diagnostics(&error)[0].code,
            "render_device_lost"
        );
        assert_eq!(cancelled.render_selection.device_generation, 0);
        assert!(!render_runtime::retry_cancelled());
        Ok(())
    }

    /// A real failure, only a harmless one. wgpu says nothing about it.
    #[test]
    fn a_picture_that_the_graphics_card_gave_up_on_is_painted_again() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("sample.nothing");
        std::fs::write(
            &path,
            r##"<scene width="64" height="36" background="#880044FF"/>"##,
        )?;
        let mut evaluator = options(&path, RenderPolicy::Strict)?;
        RENDER_TEST_STALLS.set(vec!["it waits".into()]);
        let recovered = evaluator.render(0)?;
        assert_eq!(recovered.rgba[..4], [0x88, 0, 0x44, 0xFF]);
        let notice = &recovered.diagnostics[0];
        assert_eq!(notice.code, "render_device_lost");
        assert_eq!(notice.recovery.as_deref(), Some("device_recreated"));
        let gave_up = "the graphics card gave up on \"it waits\" (";
        let gave_up = notice.message.starts_with(gave_up);
        assert!(gave_up, "{}", notice.message);
        assert!(recovered.trace.graphics.longest_pass_us.is_some());
        assert_eq!(evaluator.render_selection.device_generation, 1);
        Ok(())
    }

    #[test]
    fn a_picture_that_the_graphics_card_gave_up_on_twice_is_not_handed_out() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("sample.nothing");
        std::fs::write(
            &path,
            r##"<scene width="64" height="36" background="#880044FF"/>"##,
        )?;
        let mut evaluator = options(&path, RenderPolicy::Strict)?;
        RENDER_TEST_STALLS.set(vec!["it waits".into(); 2]);
        let error = evaluator.render(0).err();
        let error = error.context("a broken picture was handed out")?;
        let diagnostics = render_policy::diagnostics(&error);
        let codes = ["render_device_lost", "render_recovery_failed"];
        assert_eq!(diagnostics.len(), codes.len());
        for (diagnostic, code) in diagnostics.iter().zip(codes) {
            assert_eq!(diagnostic.code, code);
            let gave_up = diagnostic.message.contains("the graphics card gave up on");
            assert!(gave_up, "{}", diagnostic.message);
        }
        Ok(())
    }

    #[test]
    fn final_passes_keep_one_recovery_budget_and_replay_the_device_notice() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("sample.nothing");
        std::fs::write(
            &path,
            r##"<scene width="64" height="36" background="#880044FF"/>"##,
        )?;
        let mut evaluator = options(&path, RenderPolicy::Strict)?;
        let target = RasterTarget::native([64, 36]);
        let mut recovery = PictureRecovery::default();
        RENDER_TEST_READBACK_LOSSES.set(1);
        let first =
            evaluator.render_view_with_recovery(0, None, None, None, target, &mut recovery)?;
        assert_eq!(
            first.diagnostics[0].recovery.as_deref(),
            Some("device_recreated")
        );
        assert!(
            first.diagnostics[0]
                .message
                .contains("injected readback failure")
        );
        let second =
            evaluator.render_view_with_recovery(0, None, None, None, target, &mut recovery)?;
        assert_eq!(first.diagnostics, second.diagnostics);
        RENDER_TEST_READBACK_LOSSES.set(1);
        let error = evaluator
            .render_view_with_recovery(0, None, None, None, target, &mut recovery)
            .err()
            .context("a later pass exceeded the retry budget")?;
        assert_eq!(
            render_policy::diagnostics(&error)[0].code,
            "render_device_lost"
        );
        assert_eq!(evaluator.render_selection.device_generation, 1);
        Ok(())
    }

    #[test]
    fn sampled_font_diagnostics_follow_keys_and_survive_cached_prefixes() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let root = directory.path();
        std::fs::write(
            root.join("arithmetic.ttf"),
            include_bytes!("../../../ncf/conformance/attached-drawables/arithmetic.ttf"),
        )?;
        std::fs::write(
            root.join("ncf-fonts.json"),
            r#"[{"family":"NCF Arithmetic","weight":400,"path":"arithmetic.ttf"}]"#,
        )?;
        let path = root.join("sample.nothing");
        std::fs::write(
            &path,
            r##"<scene width="64" height="36" frame-rate="24">
<shape><text font-family="Static Missing" font-size="12">A</text><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape>
<shape translate-x="12"><text font-family="NCF Arithmetic" font-weight="700" font-size="12">A
<animate attributeName="font-family" fill="freeze"><key frame="0" value="NCF Arithmetic" ease="hold"/><key frame="1" value="Animated Missing"/></animate>
</text><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape></scene>"##,
        )?;
        let mut best = options(&path, RenderPolicy::BestEffort)?;
        let frame0 = best.render(0)?;
        let frame1 = best.render(1)?;
        assert_eq!(frame0.diagnostics.len(), 1);
        assert!(frame0.diagnostics[0].message.contains("Static Missing"));
        assert_eq!(frame1.diagnostics.len(), 2);
        assert!(
            frame1
                .diagnostics
                .iter()
                .any(|d| d.message.contains("Animated Missing"))
        );
        assert!(frame1.diagnostics.contains(&frame0.diagnostics[0]));
        let mut strict = options(&path, RenderPolicy::Strict)?;
        let error = strict
            .render(0)
            .err()
            .context("strict accepted missing font")?;
        let diagnostic = &render_policy::diagnostics(&error)[0];
        assert_eq!(diagnostic.code, "missing_font_family");
        assert_eq!(diagnostic.recovery, None);

        std::fs::write(
            &path,
            r##"<scene width="64" height="36" frame-rate="24">
<shape><rect width="32" height="18"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill>
<mask type="geometry"><shape><text font-family="Mask Missing" font-size="12">A</text></shape></mask>
</shape></scene>"##,
        )?;
        let mut mask = options(&path, RenderPolicy::Strict)?;
        let error = mask
            .render(0)
            .err()
            .context("strict accepted a substituted mask font")?;
        assert!(
            render_policy::diagnostics(&error)[0]
                .message
                .contains("Mask Missing")
        );

        std::fs::write(
            &path,
            r##"<scene width="64" height="36" frame-rate="24">
<shape><text font-family="NCF Arithmetic" font-size="12">Ж</text>
<fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape></scene>"##,
        )?;
        let mut exhausted = options(&path, RenderPolicy::BestEffort)?;
        let picture = exhausted.render(0)?;
        assert_eq!(picture.diagnostics.len(), 1);
        assert_eq!(picture.diagnostics[0].code, "missing_glyph");
        assert_eq!(
            picture.diagnostics[0].recovery.as_deref(),
            Some("missing_glyph")
        );
        let mut strict = options(&path, RenderPolicy::Strict)?;
        let error = strict
            .render(0)
            .err()
            .context("strict accepted a missing glyph")?;
        assert_eq!(render_policy::diagnostics(&error)[0].code, "missing_glyph");

        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/fonts/PT_Serif/PTSerif-Regular.ttf");
        std::fs::copy(fixture, root.join("fallback.ttf"))?;
        std::fs::write(
            root.join("ncf-fonts.json"),
            r#"[{"family":"NCF Arithmetic","weight":400,"path":"arithmetic.ttf"},{"family":"PT Serif","weight":400,"path":"fallback.ttf"}]"#,
        )?;
        let picture = options(&path, RenderPolicy::Strict)?.render(0)?;
        assert!(picture.diagnostics.is_empty());
        Ok(())
    }
}
