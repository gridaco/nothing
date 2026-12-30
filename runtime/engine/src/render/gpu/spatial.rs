//! A 3D scene: the pictures on and between its models, its own pass on the
//! graphics card, and what a path tracer needs to finish it.
use super::{
    Gpu,
    compose::Painting,
    layer::{Layer, TexelColor},
    linear,
    scenes::Extent,
};
#[cfg(any(test, feature = "cycles"))]
use crate::graphics::{AnimatedScalar, SurfaceRole};
use crate::{
    camera::PerspectiveView,
    graphics::{
        FinalKey, FinalModel, FinalRect, FinalRequest, FinalSurface, LiveSurface, PathTrace,
        SampleTime, Scene3d, StableHasher, grow,
    },
    render::{affine::SampledTransform, path_trace},
    render_policy,
    render_snapshot::{RasterTarget, RenderViewport},
};
use anyhow::{Context, Result};
use nothing_spatial::Mesh;
use std::{
    hash::{Hash, Hasher},
    sync::Arc,
};

#[cfg(test)]
mod tests;

#[cfg(any(feature = "cycles", all(test, not(nothing_n3))))]
mod reference;
#[cfg(any(feature = "cycles", all(test, not(nothing_n3))))]
pub(super) use reference::SpatialPass;

/// Authored rect lights as the renderers take them: a centre and two full edge vectors whose cross
/// product is the emission direction. The long edge is horizontal.
fn rect_lights(scene: &Scene3d) -> Vec<FinalRect> {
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
            FinalRect {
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
        if matches!(path_trace::selected()?, path_trace::Tracer::N3) {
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
        let key = self.final_key(scene, final_size, time, eye)?;
        let final_key = scene.path_trace.as_ref().map(|_| key);
        if let Some(picture) = final_key.and_then(|key| self.cache.finals.get(key, final_size)) {
            self.stats.path_traced_final += 1;
            #[cfg(nothing_n3)]
            if matches!(path_trace::selected()?, path_trace::Tracer::N3) {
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
        // Evaluate the shot once. The interactive view and the pending
        // Final borrow exactly the same posed geometry and painted artwork.
        let mut models = Vec::with_capacity(scene.models.len());
        for model in &scene.models {
            let mesh = model.key();
            let mut surfaces = Vec::with_capacity(model.surfaces.len());
            for surface in &model.surfaces {
                surfaces.push(FinalSurface {
                    slot: surface.slot.clone(),
                    texture: self.live_surface(surface, time)?.texture().clone(),
                    role: surface.role,
                    emission: surface.emission.into(),
                    glow: surface.glow.into(),
                });
            }
            models.push(FinalModel {
                content: self.cache.mesh_hashes[&mesh].1,
                mesh,
                #[cfg(nothing_n3)]
                inline: None,
                position: model.position.map(f32::from),
                rotation_degrees: [&model.rotation_x, &model.rotation_y, &model.rotation_z]
                    .map(|channel| channel.at(time)),
                parts: model
                    .parts
                    .iter()
                    .map(|p| {
                        (
                            p.prim.clone(),
                            [&p.rotation_x, &p.rotation_y, &p.rotation_z]
                                .map(|channel| channel.at(time)),
                        )
                    })
                    .collect(),
                surfaces,
            });
        }
        let mut request = FinalRequest {
            key,
            size: final_size,
            camera_position: eye.position,
            camera_rotation_degrees: eye.rotation_degrees,
            fov_y_degrees: eye.fov_y_degrees,
            models,
            rects: rect_lights(scene),
            ambient: scene.ambient.as_ref().map_or([0.; 3], |a| {
                a.color.map(|v| linear(v) * f32::from(a.intensity))
            }),
            exposure_ev: scene
                .studio
                .as_ref()
                .map_or(0., |look| look.exposure.at(time)),
            // Internal unlit groups finish in one full-size pass. Every
            // authored studio instead carries its explicit sampling recipe.
            recipe: scene.path_trace.clone().unwrap_or_else(|| PathTrace {
                samples: 1,
                bounces: 1,
                clamp: Default::default(),
                denoise: false,
                seed: 0,
            }),
        };
        let output = self.draw_spatial(scene, time, viewport, &mut request)?;
        if scene.path_trace.is_some() {
            self.stats.path_traced_draft += 1;
            self.cache.finals.want(request);
        }
        self.stats.spatial_passes += 1;
        grow(&mut self.stats.spatial_render_extent, &output);
        Ok(output)
    }

    fn draw_spatial(
        &mut self,
        scene: &Scene3d,
        time: SampleTime,
        viewport: RenderViewport,
        request: &mut FinalRequest,
    ) -> Result<wgpu::Texture> {
        match path_trace::selected()? {
            #[cfg(nothing_n3)]
            path_trace::Tracer::N3 if scene.path_trace.is_some() => self.gpu.n3_live(
                self.commands,
                request,
                &self.cache.meshes,
                viewport.raster.size,
                self.stats,
            ),
            #[cfg(nothing_n3)]
            path_trace::Tracer::N3 => {
                anyhow::ensure!(
                    scene.studio.is_none() || !request.rects.is_empty(),
                    "N3 does not support the old analytic studio environment"
                );
                for plane in &scene.planes {
                    let art = self.scene(
                        (&plane.scene, Extent::Whole),
                        time,
                        viewport.authored.into(),
                    )?;
                    request.models.push(super::n3::plane(
                        art,
                        plane.position.map(f32::from),
                        scene.pixels_per_meter.into(),
                    ));
                }
                let lights = scene
                    .lights
                    .iter()
                    .map(|light| {
                        nothing_spatial_n3::distant(
                            light.direction.map(f32::from),
                            light.color.map(|v| linear(v) * f32::from(light.intensity)),
                        )
                    })
                    .collect();
                self.gpu.n3_direct(
                    self.commands,
                    request,
                    &self.cache.meshes,
                    viewport.raster.size,
                    lights,
                    self.stats,
                )
            }
            #[cfg(any(feature = "cycles", all(test, not(nothing_n3))))]
            path_trace::Tracer::Reference => self.raster_reference(scene, time, viewport, request),
            #[cfg(not(any(nothing_n3, test, feature = "cycles")))]
            path_trace::Tracer::Reference => {
                let _ = (scene, time, viewport, request);
                anyhow::bail!("this runtime does not support 3D. N3 requires Apple silicon")
            }
        }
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
