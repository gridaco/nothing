//! One N3 renderer per compositor device. Trace into a separate picture for
//! Final, so a moving camera never contributes to the stored sample history.
mod resolve;

use super::Gpu;
use crate::graphics::{FinalPicture, FinalRequest, Meshes, PaintStats, SurfaceRole};
use anyhow::{Context, Result, ensure};
use nothing_spatial_n3::{
    self as bridge, Ink, Model, Studio, Surface,
    render::{Camera, Guides, LivePicture, Picture, Renderer},
};
use resolve::Resolve;
use std::time::Instant;

pub(super) struct Pass {
    renderer: Renderer,
    studio: Option<Studio>,
    live: Option<LivePicture>,
    resolve: Resolve,
}

fn has_artwork(request: &FinalRequest) -> bool {
    request
        .models
        .iter()
        .flat_map(|m| &m.surfaces)
        .any(|s| s.role == SurfaceRole::Unlit)
}

impl Pass {
    fn take(gpu: &Gpu, request: &FinalRequest, meshes: &Meshes) -> Result<(Box<Self>, Camera)> {
        if let Some(reason) = &gpu.card.n3_unavailable {
            anyhow::bail!("{reason}");
        }
        let mut pass = match gpu.n3.take() {
            Some(pass) => pass,
            None => Box::new(Self {
                renderer: Renderer::new(&gpu.device, &gpu.queue, bridge::SEARCH)
                    .context("start N3 on the painter's device")?,
                studio: None,
                live: None,
                resolve: Resolve::new(gpu)?,
            }),
        };
        let models = request
            .models
            .iter()
            .map(|m| {
                let mesh = meshes
                    .get(&m.mesh)
                    .with_context(|| format!("N3 mesh {} {}", m.mesh.0.display(), m.mesh.1))?;
                let surfaces = m
                    .surfaces
                    .iter()
                    .map(|s| Surface {
                        slot: &s.slot,
                        texture: &s.texture,
                        // PaintCache gives a changed drawing its own immutable texture.
                        redrawn: false,
                        ink: match s.role {
                            SurfaceRole::BaseColor => Ink::BaseColor,
                            SurfaceRole::Unlit => Ink::Unlit,
                            SurfaceRole::Emissive => Ink::Emissive {
                                emission: s.emission,
                                glow: s.glow,
                            },
                        },
                    })
                    .collect();
                Ok(Model {
                    mesh,
                    source: &m.mesh.0,
                    prim: &m.mesh.1,
                    content: m.content,
                    position: m.position,
                    rotation: m.rotation_degrees,
                    parts: m
                        .parts
                        .iter()
                        .map(|(path, r)| (path.as_str(), *r))
                        .collect(),
                    surfaces,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        if !pass
            .studio
            .as_ref()
            .is_some_and(|studio| studio.accepts(&models))
        {
            pass.live = None;
            pass.studio = Some(Studio::new(&pass.renderer, &models)?);
        }
        let lights: Vec<_> = request
            .rects
            .iter()
            .map(|r| bridge::rect(r.center, r.edge_u, r.edge_v, r.radiance))
            .collect();
        let camera = bridge::camera(
            request.camera_position,
            request.camera_rotation_degrees,
            request.fov_y_degrees,
            request.size,
        );
        let camera =
            pass.studio
                .as_mut()
                .unwrap()
                .update(&models, &lights, request.ambient, camera)?;
        Ok((pass, camera))
    }
}

/// The caller checks cancellation and device generation between batches.
/// On failure or interruption the picture drops without entering the store.
pub(crate) struct Trace {
    pass: Box<Pass>,
    picture: Picture,
}

impl Trace {
    pub(crate) fn start(gpu: &Gpu, request: &FinalRequest, meshes: &Meshes) -> Result<Self> {
        let (pass, camera) = Pass::take(gpu, request, meshes)?;
        let mut picture = pass.renderer.new_picture(request.size.into(), camera)?;
        picture.set_seed(request.recipe.seed ^ request.key.0 as u32);
        picture.set_bounces(request.recipe.bounces);
        picture.keep_layers(has_artwork(request))?;
        // The spatial trial only authors samples. The Cycles-specific indirect
        // clamp is not part of the N3 recipe. N3 samples without a firefly clamp.
        if request.recipe.denoise {
            picture.set_guides(Guides::Still)?;
        }
        Ok(Self { pass, picture })
    }

    /// Finish uses cumulative sample counts and waits for the card.
    pub(crate) fn advance(&mut self, gpu: &Gpu, samples: u32) -> Result<()> {
        let studio = self.pass.studio.as_mut().unwrap();
        self.pass
            .renderer
            .finish(&mut studio.scene, &mut self.picture, samples)?;
        gpu.card.finished()?;
        ensure!(
            !self.picture.is_provisional()
                && self.picture.samples() == samples
                && self.picture.broken_samples() == 0,
            "N3 could not finish {samples} samples"
        );
        Ok(())
    }

    pub(crate) fn picture(&mut self, gpu: &Gpu, request: &FinalRequest) -> Result<FinalPicture> {
        let mut commands = gpu.device.create_command_encoder(&Default::default());
        let target = self.pass.resolve.draw(
            gpu,
            &mut commands,
            &mut self.pass.renderer,
            &self.picture,
            request.size,
            request.exposure_ev,
        );
        let rgba = gpu.readback(commands, &target)?.pixels;
        Ok(FinalPicture {
            size: request.size,
            rgba,
        })
    }

    pub(crate) fn release(self, gpu: &Gpu) {
        gpu.n3.replace(Some(self.pass));
    }
}

impl Gpu {
    pub(super) fn n3_live(
        &self,
        commands: &mut wgpu::CommandEncoder,
        request: &FinalRequest,
        meshes: &Meshes,
        size: [u32; 2],
        stats: &mut PaintStats,
    ) -> Result<wgpu::Texture> {
        // The compositor recorded artwork into this encoder. N3 submits its
        // own work, so put those draws first on the same queue. No CPU copy.
        if request.models.iter().any(|m| !m.surfaces.is_empty()) {
            let draws = std::mem::replace(
                commands,
                self.device.create_command_encoder(&Default::default()),
            );
            self.card.started(self.queue.submit([draws.finish()]))?;
        }
        let (mut pass, camera) = Pass::take(self, request, meshes)?;
        let mut live = match pass.live.take() {
            Some(live) if live.size().to_array() == size => live,
            _ => {
                let mut live = pass.renderer.new_live_picture(size.into(), camera)?;
                live.keep_layers(has_artwork(request))?;
                live.keep_guides(Guides::Still, Guides::Still)?;
                live
            }
        };
        live.set_camera(camera);
        live.set_bounces(request.recipe.bounces);
        let scene = &mut pass.studio.as_mut().unwrap().scene;
        // A host frame has a specific time. Submit the entire quick picture
        // before returning. Never present a previous camera under a new time.
        let start = Instant::now();
        let picture = loop {
            live.advance(&mut pass.renderer, scene, live.usual_budget(scene))?;
            if let Some(picture) = live.best().filter(|p| p.camera() == &camera) {
                break picture;
            }
            // The first sample can span several submissions, especially
            // before the renderer knows how large a slice the GPU can take.
            let left = self
                .card
                .patience
                .checked_sub(start.elapsed())
                .context("N3 live picture did not finish in time")?;
            self.device.poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(left),
            })?;
            self.card.finished()?;
        };
        // During shader compilation a provisional image can omit the
        // material, its alpha or which rays see a screen. Use one complete
        // sample of this view while those pipelines become ready. Never
        // publish that sample to the Final store.
        let mut first;
        let picture = if picture.is_provisional() {
            first = pass.renderer.new_picture(live.quick_size(), camera)?;
            first.set_bounces(request.recipe.bounces);
            first.keep_layers(has_artwork(request))?;
            first.set_guides(Guides::Still)?;
            pass.renderer.finish(scene, &mut first, 1)?;
            self.card.finished()?;
            stats.n3_warmup += 1;
            &first
        } else {
            picture
        };
        ensure!(
            !picture.is_provisional(),
            "N3 live materials are incomplete"
        );
        let output = pass.resolve.draw(
            self,
            commands,
            &mut pass.renderer,
            picture,
            size,
            request.exposure_ev,
        );
        stats.n3_live += 1;
        pass.live = Some(live);
        self.n3.replace(Some(pass));
        Ok(output)
    }
}
