//! A 3D scene: the pictures on and between its models, its own pass on the
//! graphics card, and what a path tracer needs to finish it.
use super::{
    Gpu,
    compose::Painting,
    layer::{Layer, TexelColor},
    linear,
    scenes::Extent,
};
use crate::{
    camera::PerspectiveView,
    graphics::{
        AnimatedScalar, FinalKey, FinalModel, FinalRect, FinalRequest, FinalSurface, LiveSurface,
        SampleTime, Scene3d, StableHasher, SurfaceRole, grow,
    },
    render::{affine::SampledTransform, path_trace},
    render_policy,
    render_snapshot::{RasterTarget, RenderViewport},
};
use anyhow::{Context, Result};
use nothing_spatial::Mesh;
use nothing_spatial_wgpu::{
    Geometry, Light, MeshBuffers, Object, PartPose, Pose, RectLight, Renderer, Rig, Studio,
    SurfaceBinding, SurfaceMode, View,
};
use std::{
    hash::{Hash, Hasher},
    sync::Arc,
};

#[cfg(test)]
mod tests;

/// It is kept from one frame to the next.
pub(super) struct SpatialPass {
    renderer: Renderer,
    output: wgpu::Texture,
}

impl SpatialPass {
    fn new(gpu: &Gpu, size: [u32; 2]) -> Self {
        Self {
            renderer: Renderer::new(&gpu.device),
            output: gpu.render_texture("resolved spatial group", size),
        }
    }

    fn resize(&mut self, gpu: &Gpu, size: [u32; 2]) {
        if [self.output.width(), self.output.height()] != size {
            self.output = gpu.render_texture("resolved spatial group", size);
        }
    }
}

/// Authored rect lights as the renderers take them: a centre and two full edge vectors whose cross
/// product is the emission direction. The long edge is horizontal.
pub(crate) fn rect_lights(scene: &Scene3d) -> Vec<RectLight> {
    scene
        .rect_lights
        .iter()
        .map(|light| {
            let center = light.center.map(f32::from);
            let aim = light.aim.map(f32::from);
            let n = unit(std::array::from_fn(|i| aim[i] - center[i]));
            let up = if n[1].abs() > 0.999 {
                [1., 0., 0.]
            } else {
                [0., 1., 0.]
            };
            let u = unit(cross(n, up));
            let v = cross(n, u);
            let [w, h] = light.size.map(f32::from);
            RectLight {
                center,
                edge_u: u.map(|x| x * w),
                edge_v: v.map(|x| x * h),
                radiance: light.color.map(|c| linear(c) * f32::from(light.intensity)),
            }
        })
        .collect()
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: [f32; 3]) -> [f32; 3] {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    a.map(|x| x / l)
}

impl Painting<'_> {
    /// Paint a 3D scene and lay it over the picture.
    pub(super) fn lay_scene_3d(
        &mut self,
        target: &wgpu::Texture,
        scene: &Scene3d,
        time: SampleTime,
        viewport: RenderViewport,
        eye: PerspectiveView,
        transform: Option<SampledTransform>,
    ) -> Result<()> {
        let texture = self.scene_3d(scene, time, viewport, eye)?;
        let texels = RasterTarget::native([texture.width(), texture.height()]);
        let laid = Layer {
            texture: &texture,
            color: TexelColor::LinearPremultiplied,
            scale: texels.scale(viewport.authored).map(|scale| scale as f32),
            transform,
            clamp_edges: false,
        };
        self.gpu.lay(self.commands, target, &laid);
        Ok(())
    }

    /// The identity of a path-traced picture: the authored scene, the instant, the view, the
    /// output size and the geometry's bytes. Edits elsewhere in the project leave it unchanged.
    fn final_key(
        &mut self,
        scene: &Scene3d,
        size: [u32; 2],
        time: SampleTime,
        eye: PerspectiveView,
    ) -> Result<FinalKey> {
        // A picture does not depend on where a project is or how its path was spelled. So the
        // files of the models are left out, and their geometry counts instead, as the importer
        // produced it.
        let mut authored = serde_json::to_value(scene)?;
        for model in authored["models"].as_array_mut().into_iter().flatten() {
            model["source"] = serde_json::Value::Null;
        }
        let mut hasher = StableHasher::new();
        hasher.write(serde_json::to_string(&authored)?.as_bytes());
        // A scene on a surface counts with everything it shows, and with the paths of its files.
        for surface in scene.models.iter().flat_map(|model| &model.surfaces) {
            surface.scene.hash(&mut hasher);
        }
        time.frame.hash(&mut hasher);
        time.fraction().to_bits().hash(&mut hasher);
        size.hash(&mut hasher);
        for value in eye
            .position
            .into_iter()
            .chain(eye.rotation_degrees)
            .chain([eye.fov_y_degrees])
        {
            value.to_bits().hash(&mut hasher);
        }
        // The masks that a picture had with it once. Without this number, everybody's pictures
        // would be traced again.
        0usize.hash(&mut hasher);
        // Devices agree to within noise, not exactly. Keep the old Cycles
        // bytes, including its seed, and give N3 a separate domain.
        #[cfg(nothing_n3)]
        if matches!(path_trace::selected()?, path_trace::Tracer::N3 { .. }) {
            hasher.write(b"\0n3\0");
        }
        path_trace::device().hash(&mut hasher);
        for model in &scene.models {
            let key = model.key();
            let mesh = self
                .cache
                .meshes
                .get(&key)
                .context("mesh was not prepared before drawing")?;
            let content = match self.cache.mesh_hashes.get(&key) {
                Some((seen, content)) if Arc::ptr_eq(seen, mesh) => *content,
                _ => {
                    let content = mesh_content(mesh);
                    let known = (Arc::clone(mesh), content);
                    self.cache.mesh_hashes.insert(key, known);
                    content
                }
            };
            content.hash(&mut hasher);
        }
        Ok(FinalKey(hasher.finish()))
    }

    /// The scene on the surface of a model, as a texture for it.
    fn live_surface(
        &mut self,
        surface: &LiveSurface,
        time: SampleTime,
    ) -> Result<wgpu::TextureView> {
        if let Some(view) = self.cache.live_surfaces.get(surface, time) {
            return Ok(view);
        }
        // A prior view can still be bound by a recorded pass or another placement.
        // A different sample gets its own immutable result until its last user drops it.
        let texture = self
            .gpu
            .render_texture("live material artwork", surface.size);
        Gpu::clear(self.commands, &texture, wgpu::Color::TRANSPARENT);
        let (result, diagnostics) = render_policy::capture(|| {
            let artwork = (&surface.scene, Extent::Frame);
            self.lay_scene(&texture, artwork, time, surface.size.into(), None)
        });
        result?;
        let view = texture.create_view(&Default::default());
        self.cache
            .live_surfaces
            .insert(surface, time, view.clone(), diagnostics);
        Ok(view)
    }

    fn scene_3d(
        &mut self,
        scene: &Scene3d,
        time: SampleTime,
        viewport: RenderViewport,
        eye: PerspectiveView,
    ) -> Result<wgpu::Texture> {
        let gpu = self.gpu;
        // A Final uses the native raster and its camera framing as one source.
        // A preview can sample that same Final without starting another trace.
        let final_size = viewport.authored;
        let final_key = match &scene.path_trace {
            Some(_) => Some(self.final_key(scene, final_size, time, eye)?),
            None => None,
        };
        if let Some(picture) = final_key.and_then(|key| self.cache.finals.get(key, final_size)) {
            self.stats.path_traced_final += 1;
            #[cfg(nothing_n3)]
            if matches!(path_trace::selected()?, path_trace::Tracer::N3 { .. }) {
                self.stats.n3_final += 1;
            }
            return gpu.upload("path-traced spatial group", picture.size, &picture.rgba);
        }
        if let Some(picture) = &self.cache.progressive
            && final_key == Some(picture.key)
            && picture.size == final_size
        {
            self.stats.path_traced_preview += 1;
            return gpu.upload("path-traced spatial group", picture.size, &picture.rgba);
        }
        let mut planes = Vec::with_capacity(scene.planes.len());
        for plane in &scene.planes {
            let artwork = (&plane.scene, Extent::Whole);
            let texture = self.scene(artwork, time, viewport.authored.into())?;
            let [width, height] = [texture.width(), texture.height()]
                .map(|side| side as f32 / f32::from(scene.pixels_per_meter));
            let position = plane.position.map(f32::from);
            planes.push((
                texture.create_view(&Default::default()),
                Pose::plane(position, [width, 0., 0.], [0., -height, 0.]),
            ));
        }

        #[cfg(nothing_n3)]
        let live = final_key.is_some()
            && matches!(
                path_trace::selected()?,
                path_trace::Tracer::N3 { live: true }
            );
        #[cfg(not(nothing_n3))]
        let live = false;
        let mut final_models = Vec::new();
        let mut models = Vec::with_capacity(scene.models.len());
        for model in &scene.models {
            let key = model.key();
            if !live && !self.cache.mesh_buffers.contains_key(&key) {
                let mesh = self.cache.meshes.get(&key).with_context(|| {
                    format!(
                        "mesh {} from {} was not prepared before drawing",
                        key.1,
                        key.0.display()
                    )
                })?;
                let buffers = MeshBuffers::upload(&gpu.device, &gpu.queue, mesh)?;
                self.cache.mesh_buffers.insert(key.clone(), buffers);
                self.stats.mesh_uploads += 1;
            }
            let position = model.position.map(f32::from);
            let rotation = [&model.rotation_x, &model.rotation_y, &model.rotation_z]
                .map(|channel| channel.at(time));
            let mut surfaces = Vec::with_capacity(model.surfaces.len());
            for surface in &model.surfaces {
                let texture = self.live_surface(surface, time)?;
                // The rasterizer shows a screen as authored. Its light on the scene is Final's work.
                let mode = match surface.role {
                    SurfaceRole::Unlit | SurfaceRole::Emissive => SurfaceMode::Unlit,
                    SurfaceRole::BaseColor => SurfaceMode::BaseColor,
                };
                surfaces.push((surface.slot.as_str(), texture, mode));
            }
            let parts: Vec<_> = model
                .parts
                .iter()
                .map(|p| PartPose {
                    path: &p.prim,
                    rotation_degrees: [&p.rotation_x, &p.rotation_y, &p.rotation_z]
                        .map(|channel| channel.at(time)),
                })
                .collect();
            if final_key.is_some() {
                final_models.push(FinalModel {
                    mesh: key.clone(),
                    content: self.cache.mesh_hashes.get(&key).map_or(0, |m| m.1),
                    position,
                    rotation_degrees: rotation,
                    parts: parts
                        .iter()
                        .map(|p| (p.path.to_string(), p.rotation_degrees))
                        .collect(),
                    surfaces: model
                        .surfaces
                        .iter()
                        .zip(&surfaces)
                        .map(|(surface, (_, view, _))| FinalSurface {
                            slot: surface.slot.clone(),
                            texture: view.texture().clone(),
                            role: surface.role,
                            emission: surface.emission.into(),
                            glow: surface.glow.into(),
                        })
                        .collect(),
                });
            }
            models.push((key, Pose::rigid(position, rotation), surfaces, parts));
        }
        let view = View {
            position: eye.position,
            rotation_degrees: eye.rotation_degrees,
            fov_y_degrees: eye.fov_y_degrees,
        };
        let lights: Vec<_> = scene
            .lights
            .iter()
            .map(|light| Light {
                direction: light.direction.map(f32::from),
                radiance: light.color.map(|v| linear(v) * f32::from(light.intensity)),
            })
            .collect();
        let rects = rect_lights(scene);
        let rig = (!rects.is_empty()).then(|| Rig {
            rects: &rects,
            ambient: scene.ambient.as_ref().map_or([0.; 3], |a| {
                a.color.map(|v| linear(v) * f32::from(a.intensity))
            }),
        });
        let sample = |channel: &AnimatedScalar| channel.at(time);
        if let (Some(key), Some(recipe), Some(rig)) = (final_key, &scene.path_trace, &rig) {
            self.stats.path_traced_draft += 1;
            let request = FinalRequest {
                key,
                size: final_size,
                camera_position: view.position,
                camera_rotation_degrees: view.rotation_degrees,
                fov_y_degrees: view.fov_y_degrees,
                models: final_models,
                rects: rects
                    .iter()
                    .map(|r| FinalRect {
                        center: r.center,
                        edge_u: r.edge_u,
                        edge_v: r.edge_v,
                        radiance: r.radiance,
                    })
                    .collect(),
                ambient: rig.ambient,
                exposure_ev: scene
                    .studio
                    .as_ref()
                    .map_or(0., |look| sample(&look.exposure)),
                recipe: recipe.clone(),
            };
            #[cfg(nothing_n3)]
            if live {
                let output = gpu.n3_live(
                    self.commands,
                    &request,
                    &self.cache.meshes,
                    viewport.raster.size,
                    self.stats,
                )?;
                self.cache.finals.want(request);
                self.stats.spatial_passes += 1;
                grow(&mut self.stats.spatial_render_extent, &output);
                return Ok(output);
            }
            self.cache.finals.want(request);
        }
        let bindings: Vec<Vec<_>> = models
            .iter()
            .map(|(_, _, surfaces, _)| {
                surfaces
                    .iter()
                    .map(|(slot, texture, mode)| SurfaceBinding {
                        slot,
                        texture,
                        mode: *mode,
                    })
                    .collect()
            })
            .collect();
        let mut objects = Vec::with_capacity(models.len() + planes.len());
        for ((key, pose, _, parts), surfaces) in models.iter().zip(&bindings) {
            let mesh = &self.cache.mesh_buffers[key];
            let geometry = if scene.studio.is_some()
                || !scene.rect_lights.is_empty()
                || !surfaces.is_empty()
                || !parts.is_empty()
            {
                Geometry::Model {
                    mesh,
                    surfaces,
                    parts,
                }
            } else {
                Geometry::Mesh(mesh)
            };
            objects.push(Object {
                id: None,
                pose: *pose,
                geometry,
            });
        }
        for (texture, pose) in &planes {
            objects.push(Object {
                id: None,
                pose: *pose,
                geometry: Geometry::Plane(texture),
            });
        }

        let mut state = gpu.spatial.borrow_mut();
        let pass = state.get_or_insert_with(|| SpatialPass::new(gpu, viewport.raster.size));
        pass.resize(gpu, viewport.raster.size);
        let projection = view.with_viewport(viewport.authored);
        if scene.studio.is_some() || rig.is_some() {
            let studio = scene
                .studio
                .as_ref()
                .map_or_else(Studio::default, |look| Studio {
                    environment_rotation_degrees: sample(&look.environment_rotation),
                    environment_intensity: sample(&look.environment_intensity),
                    exposure_ev: sample(&look.exposure),
                    shadow_center: look.shadow_center.map(f32::from),
                    shadow_extent: look.shadow_extent.into(),
                    shadow_bias: look.shadow_bias.into(),
                    shadow_softness: look.shadow_softness.into(),
                });
            pass.renderer.record_studio_rig(
                self.commands,
                &pass.output,
                projection,
                &objects,
                &lights,
                None,
                &studio,
                rig.as_ref(),
            )?;
        } else {
            pass.renderer.record(
                self.commands,
                &pass.output,
                projection,
                &objects,
                &lights,
                None,
            )?;
        }
        self.stats.spatial_passes += 1;
        grow(&mut self.stats.spatial_render_extent, &pass.output);
        Ok(pass.output.clone())
    }
}

/// Everything of an imported mesh that a renderer reads.
pub(crate) fn mesh_content(mesh: &Mesh) -> u64 {
    let mut h = StableHasher::new();
    mesh.vertices.len().hash(&mut h);
    for v in &mesh.vertices {
        for f in v.position.into_iter().chain(v.normal).chain(v.uv) {
            h.write_u32(f.to_bits());
        }
        h.write_u32(v.material);
    }
    mesh.indices.hash(&mut h);
    // Their debug form names every field, including ones added later.
    format!("{:?}{:?}", mesh.materials, mesh.parts).hash(&mut h);
    mesh.images.len().hash(&mut h);
    for image in &mesh.images {
        [image.width, image.height].hash(&mut h);
        image.rgba.hash(&mut h);
    }
    h.finish()
}
