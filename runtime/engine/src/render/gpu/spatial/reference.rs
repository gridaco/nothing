//! Checkout comparison only. This renderer is absent from native packages.
use super::*;
use nothing_spatial_wgpu::{
    Geometry, Light, MeshBuffers, Object, PartPose, Pose, RectLight, Renderer, Rig, Studio,
    SurfaceBinding, SurfaceMode, View,
};

/// It is kept from one frame to the next.
pub(in crate::render::gpu) struct SpatialPass {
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

impl Painting<'_> {
    pub(super) fn raster_reference(
        &mut self,
        scene: &Scene3d,
        time: SampleTime,
        viewport: RenderViewport,
        request: &FinalRequest,
    ) -> Result<wgpu::Texture> {
        let gpu = self.gpu;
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

        let mut models = Vec::with_capacity(request.models.len());
        for model in &request.models {
            let key = model.mesh.clone();
            if !self.cache.mesh_buffers.contains_key(&key) {
                let mesh = self
                    .cache
                    .meshes
                    .get(&key)
                    .context("missing reference mesh")?;
                let buffers = MeshBuffers::upload(&gpu.device, &gpu.queue, mesh)?;
                self.cache.mesh_buffers.insert(key.clone(), buffers);
                self.stats.mesh_uploads += 1;
            }
            let surfaces: Vec<_> = model
                .surfaces
                .iter()
                .map(|surface| {
                    let mode = match surface.role {
                        SurfaceRole::Unlit | SurfaceRole::Emissive => SurfaceMode::Unlit,
                        SurfaceRole::BaseColor => SurfaceMode::BaseColor,
                    };
                    (
                        surface.slot.as_str(),
                        surface.texture.create_view(&Default::default()),
                        mode,
                    )
                })
                .collect();
            let parts: Vec<_> = model
                .parts
                .iter()
                .map(|(path, rotation)| PartPose {
                    path,
                    rotation_degrees: *rotation,
                })
                .collect();
            models.push((
                key,
                Pose::rigid(model.position, model.rotation_degrees),
                surfaces,
                parts,
            ));
        }
        let view = View {
            position: request.camera_position,
            rotation_degrees: request.camera_rotation_degrees,
            fov_y_degrees: request.fov_y_degrees,
        };
        let lights: Vec<_> = scene
            .lights
            .iter()
            .map(|light| Light {
                direction: light.direction.map(f32::from),
                radiance: light.color.map(|v| linear(v) * f32::from(light.intensity)),
            })
            .collect();
        let rects: Vec<_> = request
            .rects
            .iter()
            .map(|r| RectLight {
                center: r.center,
                edge_u: r.edge_u,
                edge_v: r.edge_v,
                radiance: r.radiance,
            })
            .collect();
        let rig = (!rects.is_empty()).then_some(Rig {
            rects: &rects,
            ambient: request.ambient,
        });
        let sample = |channel: &AnimatedScalar| channel.at(time);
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
        Ok(pass.output.clone())
    }
}
