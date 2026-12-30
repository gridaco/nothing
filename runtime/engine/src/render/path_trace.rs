//! Path-traced Final for a spatial group, on N3 or Cycles.
//! The request is one evaluated instant; nothing here reads the timeline.
use crate::graphics::{FinalPicture, FinalRequest};
use anyhow::Result;
use std::sync::Arc;

/// N3 paints the entire studio. The comparison build can select the old
/// raster and Cycles pair explicitly. The document never picks a renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tracer {
    #[cfg(nothing_n3)]
    N3,
    #[cfg(any(not(nothing_n3), feature = "cycles"))]
    Reference,
}

pub(crate) fn selected() -> Result<Tracer> {
    let mode = std::env::var("NOTHING_3D");
    match mode.as_deref() {
        #[cfg(nothing_n3)]
        Err(std::env::VarError::NotPresent) | Ok("n3") => Ok(Tracer::N3),
        #[cfg(not(nothing_n3))]
        Err(std::env::VarError::NotPresent) => Ok(Tracer::Reference),
        #[cfg(not(nothing_n3))]
        Ok("n3") => {
            anyhow::bail!("N3 requires an Apple silicon build with --features n3")
        }
        #[cfg(feature = "cycles")]
        Ok("cycles") => Ok(Tracer::Reference),
        #[cfg(not(feature = "cycles"))]
        Ok("cycles") => {
            anyhow::bail!("Cycles is only available in a checkout built with --features cycles")
        }
        _ => anyhow::bail!("NOTHING_3D must be n3 or cycles"),
    }
}

/// Asks a path-traced render to stop, from another thread. The request stands until `rearm`:
/// a render in flight returns an error within a few samples, and one that starts while the
/// request stands returns at once. The tracer stays usable either way.
#[derive(Clone, Default)]
pub struct FinalCancel(Arc<std::sync::atomic::AtomicBool>);

impl FinalCancel {
    pub fn cancel(&self) {
        self.0.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    /// Withdraw the request, ahead of a render that should run.
    pub fn rearm(&self) {
        self.0.store(false, std::sync::atomic::Ordering::Relaxed);
    }
    #[cfg_attr(not(any(feature = "cycles", nothing_n3)), allow(dead_code))]
    pub(crate) fn flag(&self) -> &std::sync::atomic::AtomicBool {
        &self.0
    }
}

/// Distinguish the N3 recipe from each of the existing Cycles devices.
pub(crate) fn device() -> String {
    #[cfg(nothing_n3)]
    if matches!(selected(), Ok(Tracer::N3)) {
        return nothing_spatial_n3::REVISION.into();
    }
    std::env::var("NOTHING_CYCLES_DEVICE").unwrap_or_else(|_| "METAL".into())
}

/// Why a path-traced scene cannot be finished in this build, or `None` when it can.
pub(crate) fn unavailable() -> Option<&'static str> {
    #[cfg(nothing_n3)]
    if matches!(selected(), Ok(Tracer::N3)) {
        return None;
    }
    #[cfg(feature = "cycles")]
    {
        (!cycles_rs::available())
            .then_some("this build has no Cycles bundle; provision libs/cycles-rs and rebuild")
    }
    #[cfg(not(feature = "cycles"))]
    {
        Some(
            "this build cannot use Cycles. Use --features n3 on Apple silicon or provision Cycles and build with --features cycles",
        )
    }
}

/// Nothing's display transform, as in the rasterizer's film pass: exposure, identity below 0.7, a
/// continuous shoulder above. Returns the bytes of a premultiplied sRGB group texture.
#[cfg(any(feature = "cycles", test))]
pub(crate) fn finish(linear_premultiplied: &[f32], exposure_ev: f32) -> Vec<u8> {
    let gain = exposure_ev.exp2();
    let encode = |c: f32| {
        let c = c.clamp(0., 1.);
        let e = if c <= 0.003_130_8 {
            12.92 * c
        } else {
            1.055 * c.powf(1. / 2.4) - 0.055
        };
        (e * 255.).round() as u8
    };
    let mut out = Vec::with_capacity(linear_premultiplied.len());
    for p in linear_premultiplied.as_chunks::<4>().0 {
        let a = p[3].clamp(0., 1.);
        for &c in &p[..3] {
            let straight = (c / a.max(1e-7)).max(0.) * gain;
            let excess = (straight - 0.7).max(0.);
            out.push(encode(
                (straight.min(0.7) + 0.3 * excess / (0.3 + excess)) * a,
            ));
        }
        out.push((a * 255.).round() as u8);
    }
    out
}

#[cfg(feature = "cycles")]
mod cycles {
    use super::*;
    use crate::graphics::{FinalModel, Meshes, SurfaceRole};
    use anyhow::{Context, ensure};
    use cycles_rs::{ImageId, LightId, ObjectId, Outputs, Recipe, Session, SurfaceTexture};
    use nothing_spatial::Mesh;
    use nothing_spatial_cycles::{materials, objects, pose};
    use std::hash::{Hash, Hasher};

    struct Model {
        objects: Vec<Option<ObjectId>>,
        images: Vec<ImageId>,
    }

    struct Scene {
        signature: u64,
        progressive: bool,
        session: Session,
        models: Vec<Model>,
        lights: Vec<LightId>,
        /// What the session was last given. Re-sending an unchanged light or background makes
        /// Cycles rebuild its light tree or recompile the background shader for nothing.
        rects: Vec<[[f32; 3]; 4]>,
        ambient: Option<[f32; 3]>,
    }

    /// Live Cycles sessions, one per set of models and surface roles. Geometry and materials are
    /// uploaded once; a request then moves parts, swaps artwork and renders.
    #[derive(Default)]
    pub(crate) struct PathTracer {
        scenes: Vec<Scene>,
        cancel: FinalCancel,
    }

    /// What must be rebuilt rather than updated when it changes.
    fn signature(request: &FinalRequest) -> u64 {
        let mut h = crate::graphics::StableHasher::new();
        for model in &request.models {
            model.mesh.hash(&mut h);
            model.content.hash(&mut h);
            for s in &model.surfaces {
                s.slot.hash(&mut h);
                (s.role as u8).hash(&mut h);
                s.emission.to_bits().hash(&mut h);
                s.glow.to_bits().hash(&mut h);
            }
        }
        request.rects.len().hash(&mut h);
        h.finish()
    }

    fn rect_values(r: &crate::graphics::FinalRect) -> [[f32; 3]; 4] {
        [r.center, r.edge_u, r.edge_v, r.radiance]
    }

    /// Live surfaces are premultiplied sRGB; Cycles takes unassociated pixels.
    fn unassociated(mut rgba: Vec<u8>) -> Vec<u8> {
        let decode = |v: u8| {
            let x = f32::from(v) / 255.;
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        for p in rgba.as_chunks_mut::<4>().0 {
            if p[3] == 0 || p[3] == 255 {
                continue;
            }
            let a = f32::from(p[3]) / 255.;
            for c in &mut p[..3] {
                let straight = (decode(*c) / a).clamp(0., 1.);
                let e = if straight <= 0.003_130_8 {
                    12.92 * straight
                } else {
                    1.055 * straight.powf(1. / 2.4) - 0.055
                };
                *c = (e * 255.).round() as u8;
            }
        }
        rgba
    }

    impl Scene {
        fn build(
            request: &FinalRequest,
            meshes: &Meshes,
            signature: u64,
            progressive: bool,
        ) -> Result<Self> {
            let mut session = if progressive {
                Session::with_snapshots(&super::device(), 0)?
            } else {
                Session::new(&super::device(), 0)?
            };
            let mut models = Vec::new();
            for (index, model) in request.models.iter().enumerate() {
                let mesh = meshes
                    .get(&model.mesh)
                    .context("mesh for a path-traced model")?;
                let mut images = Vec::new();
                for _ in &model.surfaces {
                    images.push(session.image([2, 2], true, &[0; 16])?);
                }
                let artwork = |slot: &str| {
                    let Some(i) = model.surfaces.iter().position(|s| s.slot == slot) else {
                        return SurfaceTexture::None;
                    };
                    let s = &model.surfaces[i];
                    match s.role {
                        SurfaceRole::BaseColor => SurfaceTexture::BaseColor(images[i]),
                        SurfaceRole::Emissive => SurfaceTexture::Emission {
                            image: images[i],
                            scale: s.emission,
                            glow: s.glow,
                        },
                        // Shown as authored, lighting nothing.
                        SurfaceRole::Unlit => SurfaceTexture::Emission {
                            image: images[i],
                            scale: 1.,
                            glow: 0.,
                        },
                    }
                };
                let materials = materials(&mut session, mesh, artwork)?;
                let objects = objects(&mut session, mesh, &materials, index as u32 + 1)?;
                models.push(Model { objects, images });
            }
            let lights = request
                .rects
                .iter()
                .map(|r| session.rect_light(r.center, r.edge_u, r.edge_v, r.radiance, false))
                .collect::<Result<_>>()?;
            Ok(Self {
                signature,
                progressive,
                session,
                models,
                lights,
                rects: request.rects.iter().map(rect_values).collect(),
                ambient: None,
            })
        }

        fn place(&mut self, model: &FinalModel, state: usize, mesh: &Mesh) -> Result<()> {
            let instance = pose::rigid(model.position, model.rotation_degrees);
            let overrides: Vec<(&str, [f32; 3])> =
                model.parts.iter().map(|(p, r)| (p.as_str(), *r)).collect();
            let world = pose::part_transforms(mesh, &instance, &overrides);
            for (object, m) in self.models[state].objects.iter().zip(&world) {
                if let Some(object) = object {
                    self.session.transform(*object, m)?;
                }
            }
            Ok(())
        }
    }

    impl PathTracer {
        pub(crate) fn canceller(&self) -> FinalCancel {
            self.cancel.clone()
        }

        /// `artwork[m][s]` holds the read-back pixels of model m's surface s.
        pub(crate) fn render(
            &mut self,
            request: &FinalRequest,
            meshes: &Meshes,
            artwork: Vec<Vec<Vec<u8>>>,
            preview: Option<&mut dyn FnMut(Vec<u8>)>,
        ) -> Result<FinalPicture> {
            // Building a scene and uploading artwork is not worth starting for a picture
            // nobody waits for any more.
            ensure!(
                !self
                    .cancel
                    .flag()
                    .load(std::sync::atomic::Ordering::Relaxed),
                "path-traced Final was interrupted"
            );
            let signature = signature(request);
            let progressive = preview.is_some();
            let index =
                match self.scenes.iter().position(|scene| {
                    scene.signature == signature && scene.progressive == progressive
                }) {
                    Some(index) => index,
                    None => {
                        // Each session holds device memory; keep the two most recent scenes.
                        if self.scenes.len() >= 2 {
                            self.scenes.remove(0);
                        }
                        self.scenes
                            .push(Scene::build(request, meshes, signature, progressive)?);
                        self.scenes.len() - 1
                    }
                };
            let scene = &mut self.scenes[index];
            for (m, (model, pixels)) in request.models.iter().zip(artwork).enumerate() {
                let mesh = meshes
                    .get(&model.mesh)
                    .context("mesh for a path-traced model")?;
                scene.place(model, m, mesh)?;
                for (s, (surface, rgba)) in model.surfaces.iter().zip(pixels).enumerate() {
                    let size = [surface.texture.width(), surface.texture.height()];
                    scene.session.update_image(
                        scene.models[m].images[s],
                        size,
                        &unassociated(rgba),
                    )?;
                }
            }
            for (i, r) in request.rects.iter().enumerate() {
                if scene.rects[i] != rect_values(r) {
                    scene.session.update_rect_light(
                        scene.lights[i],
                        r.center,
                        r.edge_u,
                        r.edge_v,
                        r.radiance,
                    )?;
                    scene.rects[i] = rect_values(r);
                }
            }
            if scene.ambient != Some(request.ambient) {
                scene.session.background(request.ambient, true);
                scene.ambient = Some(request.ambient);
            }
            let [x, y, z] = pose::axes(request.camera_rotation_degrees);
            scene.session.camera(
                request.camera_position,
                x,
                y,
                z.map(|v| -v),
                request.fov_y_degrees,
                0.01,
            )?;
            let recipe = Recipe {
                samples: request.recipe.samples,
                max_bounces: request.recipe.bounces,
                clamp_indirect: request.recipe.clamp.into(),
                denoise: request.recipe.denoise,
                // A frame's sample pattern follows from its identity, never from render order.
                seed: (request.recipe.seed ^ request.key.0 as u32) & 0x7fff_ffff,
            };
            let outputs = Outputs {
                stop: Some(self.cancel.flag()),
                ..Default::default()
            };
            let frame = if let Some(preview) = preview {
                scene
                    .session
                    .render_progressive(request.size, &recipe, outputs, &mut |linear| {
                        preview(finish(linear, request.exposure_ev));
                    })
            } else {
                scene.session.render_with(request.size, &recipe, outputs)
            }?;
            ensure!(
                frame.color.len() == (request.size[0] * request.size[1] * 4) as usize,
                "Cycles returned an unexpected picture size"
            );
            Ok(FinalPicture {
                size: request.size,
                rgba: finish(&frame.color, request.exposure_ev),
            })
        }
    }
}

#[cfg(feature = "cycles")]
pub(crate) use cycles::PathTracer;

#[cfg(not(feature = "cycles"))]
#[derive(Default)]
pub(crate) struct PathTracer(FinalCancel);

#[cfg(not(feature = "cycles"))]
impl PathTracer {
    pub(crate) fn canceller(&self) -> FinalCancel {
        self.0.clone()
    }
}

type Show<'a> = &'a mut dyn FnMut(&mut crate::Engine, Vec<u8>);

impl crate::Engine {
    pub(crate) fn trace_spatial(
        &mut self,
        request: &FinalRequest,
        preview: Option<Show<'_>>,
    ) -> Result<FinalPicture> {
        match selected()? {
            #[cfg(nothing_n3)]
            Tracer::N3 => self.trace_n3(request, preview),
            #[cfg(not(any(feature = "cycles", nothing_n3)))]
            Tracer::Reference => {
                let _ = (request, preview);
                anyhow::bail!("{}", unavailable().expect("Cycles is absent"))
            }
            #[cfg(feature = "cycles")]
            Tracer::Reference => {
                if let Some(why) = unavailable() {
                    anyhow::bail!("{why}");
                }
                // Only Cycles has a separate device. N3 samples the original bindings.
                let artwork = request
                    .models
                    .iter()
                    .map(|model| {
                        model
                            .surfaces
                            .iter()
                            .map(|s| self.gpu.read_texture(&s.texture))
                            .collect()
                    })
                    .collect::<Result<Vec<_>>>()?;
                if let Some(show) = preview {
                    let mut tracer = std::mem::take(&mut self.path_tracer);
                    let meshes = self.graphics.meshes.clone();
                    let result = tracer.render(
                        request,
                        &meshes,
                        artwork,
                        Some(&mut |rgba| show(self, rgba)),
                    );
                    self.path_tracer = tracer;
                    result
                } else {
                    self.path_tracer
                        .render(request, &self.graphics.meshes, artwork, None)
                }
            }
        }
    }

    #[cfg(nothing_n3)]
    fn trace_n3(
        &mut self,
        request: &FinalRequest,
        mut preview: Option<Show<'_>>,
    ) -> Result<FinalPicture> {
        use super::gpu::n3::Trace;
        use std::sync::atomic::Ordering;
        let cancel = self.final_cancel();
        let interrupted = || cancel.flag().load(Ordering::Relaxed);
        let message = "path-traced Final was interrupted";
        let generation = self.render_selection.device_generation;
        anyhow::ensure!(!interrupted(), message);
        let mut trace = Trace::start(&self.gpu, request, &self.graphics.meshes)?;
        let mut done = 0u32;
        let samples = request.recipe.samples;
        loop {
            if interrupted() {
                break;
            }
            let next = if done == 0 {
                1
            } else if done == 1 {
                4
            } else {
                done.saturating_add(4)
            };
            done = next.min(samples);
            trace.advance(&self.gpu, done)?;
            if interrupted() {
                break;
            }
            if done == samples {
                let result = trace.picture(&self.gpu, request)?;
                trace.release(&self.gpu);
                anyhow::ensure!(!interrupted(), message);
                return Ok(result);
            }
            if let Some(show) = preview.as_deref_mut()
                && (done <= 4 || done % 16 == 0)
            {
                let picture = trace.picture(&self.gpu, request)?;
                show(self, picture.rgba);
                anyhow::ensure!(
                    generation == self.render_selection.device_generation,
                    "compositor device changed during N3 refinement"
                );
            }
        }
        // Drop the interrupted sample history but keep geometry and compiled
        // shaders on the device for the frame that replaced this one.
        trace.release(&self.gpu);
        anyhow::bail!(message)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_cpu_finish_matches_the_film_curve() {
        // Opaque: 0.5 is below the knee; 1.7 is 0.7 + 0.3 * 1.0 / 1.3.
        let bytes = super::finish(&[0.5, 1.7, 0., 1., 0.25, 0.25, 0.25, 0.5], 0.);
        assert_eq!(bytes[0], 188);
        assert_eq!(
            bytes[1],
            (255. * (1.055 * (0.7f32 + 0.3 / 1.3).powf(1. / 2.4) - 0.055)).round() as u8
        );
        assert_eq!(&bytes[2..4], [0, 255]);
        // Half coverage of straight 0.5 stays premultiplied 0.25.
        assert_eq!(bytes[4], 137);
        assert_eq!(bytes[7], 128);
        // One stop up doubles the straight value before the curve.
        assert_eq!(super::finish(&[0.25, 0., 0., 1.], 1.)[0], 188);
    }
}

#[cfg(all(test, feature = "cycles"))]
mod revision {
    #[test]
    fn stored_pictures_are_keyed_by_the_bridge_that_is_linked() {
        assert_eq!(crate::graphics::FINAL_TRACER, cycles_rs::REVISION);
    }
}
