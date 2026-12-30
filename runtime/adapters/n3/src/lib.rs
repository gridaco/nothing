//! Nothing's evaluated spatial models on the painter's Metal device.
//! No timeline, asset reader, application or window lives here.
#![cfg(all(target_os = "macos", target_arch = "aarch64"))]

mod materials;
mod model;
#[cfg(test)]
mod tests;

use anyhow::{Context, Result, ensure};
use n3_render::{
    Camera, Light, LightForm, LightId, Needs, Projection, RaySearch, Renderer, Scene, Sky,
    glam::{DAffine3, DVec3, Vec3},
};
use nothing_spatial::{Mesh, pose};

pub use n3_render as render;

/// The bridge, sampling, denoising and display transform are part of this identity.
pub const REVISION: &str = "n3-render 3c51de3fd6d0bc66d3e877b9e83c5294707fe9d3, nothing bridge 1";
pub const SEARCH: RaySearch = RaySearch::Software;

/// Run the painter as usual on the same queue. Keep wgpu's indirect-call validation.
pub fn require(adapter: &wgpu::Adapter, descriptor: &mut wgpu::DeviceDescriptor<'_>) -> Result<()> {
    let needs = Needs::of(adapter, SEARCH);
    descriptor.required_features |= needs.features;
    let unsupported = descriptor.required_features - adapter.features();
    ensure!(
        unsupported.is_empty(),
        "N3 on {} needs {unsupported:?}",
        adapter.get_info().name
    );
    descriptor.required_limits = descriptor
        .required_limits
        .clone()
        .or_better_values_from(&needs.limits);
    let mut missing = Vec::new();
    descriptor.required_limits.check_limits_with_fail_fn(
        &adapter.limits(),
        false,
        |name, need, have| {
            missing.push(format!("{name} requires {need}, have {have}"));
        },
    );
    ensure!(
        missing.is_empty(),
        "N3 on {}: {}",
        adapter.get_info().name,
        missing.join(", ")
    );
    Ok(())
}

/// Row-major rigid matrix to N3's column vectors. Both sides use right-handed Y-up metres.
fn transform(m: pose::M34) -> DAffine3 {
    let column = |i: usize| DVec3::new(m[i].into(), m[i + 4].into(), m[i + 8].into());
    DAffine3::from_cols(column(0), column(1), column(2), column(3))
}

pub fn camera(position: [f32; 3], rotation: [f32; 3], fov_y: f32, size: [u32; 2]) -> Camera {
    let aspect = size[0] as f32 / size[1] as f32;
    let mut camera = Camera::centered(
        transform(pose::rigid(position, rotation)),
        Projection::Perspective,
        (0.5 * fov_y.to_radians()).tan() * aspect,
        aspect,
    );
    camera.near = 0.01;
    camera
}

/// Full edges. Nothing shines along u × v, N3 along up × right.
pub fn rect(center: [f32; 3], u: [f32; 3], v: [f32; 3], radiance: [f32; 3]) -> Light {
    Light {
        form: LightForm::Rectangle {
            center: Vec3::from(center).as_dvec3(),
            right: u.into(),
            up: -Vec3::from(v),
        },
        radiance: radiance.into(),
        seen_by_camera: false,
        beam: None,
    }
}

/// The host gives irradiance on a face normal to the beam. N3 takes
/// radiance over a narrow, finite disc with the same integrated power.
pub fn distant(direction: [f32; 3], irradiance: [f32; 3]) -> Light {
    let angle = 0.5_f32.to_radians();
    Light {
        form: LightForm::Sun {
            direction: Vec3::from(direction).normalize(),
            angle,
        },
        radiance: Vec3::from(irradiance) / (std::f32::consts::PI * (angle * 0.5).sin().powi(2)),
        seen_by_camera: false,
        beam: None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    Unlit,
    BaseColor,
    Emissive { emission: f32, glow: f32 },
}

/// Borrowed from an already submitted paint pass on this very device.
/// A texture can stay bound as long as it lives. Set `redrawn` for in-place updates.
pub struct Surface<'a> {
    pub slot: &'a str,
    pub texture: &'a wgpu::Texture,
    pub redrawn: bool,
    pub ink: Ink,
}

pub struct Model<'a> {
    pub mesh: &'a Mesh,
    pub source: &'a std::path::Path,
    pub prim: &'a str,
    pub content: u64,
    pub position: [f32; 3],
    pub rotation: [f32; 3],
    pub parts: Vec<(&'a str, [f32; 3])>,
    pub surfaces: Vec<Surface<'a>>,
}

/// A scene retains shapes, shader graphs and texture bindings across views.
/// A change of pose updates placements without uploading geometry again.
pub struct Studio {
    pub scene: Scene,
    models: Vec<model::Placed>,
    lights: Vec<LightId>,
    ambient: Option<[f32; 3]>,
}

impl Studio {
    pub fn new(renderer: &Renderer, models: &[Model<'_>]) -> Result<Self> {
        let mut scene = renderer.new_scene()?;
        let models = models
            .iter()
            .map(|model| {
                model::Placed::add(&mut scene, model).with_context(|| {
                    format!("N3 model {} prim {}", model.source.display(), model.prim)
                })
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            scene,
            models,
            lights: Vec::new(),
            ambient: None,
        })
    }

    pub fn accepts(&self, models: &[Model<'_>]) -> bool {
        self.models.len() == models.len()
            && self
                .models
                .iter()
                .zip(models)
                .all(|(placed, model)| placed.accepts(model))
    }

    /// N3 normally sets its floating origin from the first eye it sees, then
    /// reuses it for nearby views. A timeline can begin anywhere. Subtract
    /// this eye from placements and lights in f64 before GPU rounding, so the
    /// same frame has the same coordinates even after a reverse seek.
    pub fn update(
        &mut self,
        models: &[Model<'_>],
        lights: &[Light],
        ambient: [f32; 3],
        mut camera: Camera,
    ) -> Result<Camera> {
        let origin = camera.to_world.translation;
        camera.to_world.translation = DVec3::ZERO;
        ensure!(
            self.accepts(models),
            "the models or their material bindings changed"
        );
        for (placed, model) in self.models.iter_mut().zip(models) {
            placed
                .update(&mut self.scene, model, origin)
                .with_context(|| {
                    format!("N3 model {} prim {}", model.source.display(), model.prim)
                })?;
        }
        for id in self.lights.drain(lights.len().min(self.lights.len())..) {
            self.scene.remove_light(id)?;
        }
        for (i, mut light) in lights.iter().copied().enumerate() {
            match &mut light.form {
                LightForm::Rectangle { center, .. } => *center -= origin,
                LightForm::Sun { .. } => {}
                _ => anyhow::bail!("N3 light {i} has an unsupported form"),
            }
            if let Some(&id) = self.lights.get(i) {
                if self.scene.light(id) != Some(&light) {
                    self.scene
                        .set_light(id, light)
                        .with_context(|| format!("N3 light {i}"))?;
                }
            } else {
                self.lights.push(
                    self.scene
                        .add_light(light)
                        .with_context(|| format!("N3 light {i}"))?,
                );
            }
        }
        if self.ambient != Some(ambient) {
            self.scene.set_sky(Sky {
                light: ambient.into(),
                backdrop: None,
            })?;
            self.ambient = Some(ambient);
        }
        Ok(camera)
    }
}
