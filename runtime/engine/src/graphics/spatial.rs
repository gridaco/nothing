//! Models in 3D, their light, and the scenes on them. Positions are in metres,
//! and Y points up.
use super::{AnimatedScalar, Scalar, SceneLayer};
use anyhow::{Result, ensure};
use serde::Serialize;
use std::{collections::HashSet, path::PathBuf};

// The key of a finished picture is made of these as JSON. Changing the name of
// a field, or when it is written, means that everybody's pictures are traced
// again.

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Scene3d {
    pub pixels_per_meter: Scalar,
    pub lights: Vec<DistantLight>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub studio: Option<StudioLook>,
    pub models: Vec<UsdInstance>,
    pub planes: Vec<ScenePlane>,
    /// Area lights any renderer can reproduce. With at least one, the scene is lit by its rect
    /// lights and `ambient`, and the analytic studio environment is not used.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rect_lights: Vec<RectLight>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ambient: Option<AmbientLight>,
    /// Ask for a path-traced Final. The rasterizer then supplies the Draft.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path_trace: Option<PathTrace>,
}

/// A one-sided rectangle centred at `center`, facing `aim`, with its long edge horizontal.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RectLight {
    pub center: [Scalar; 3],
    pub aim: [Scalar; 3],
    /// Width and height in metres.
    pub size: [Scalar; 2],
    /// Emitted scene-linear radiance for white.
    pub intensity: Scalar,
    pub color: [u8; 3],
}

/// Constant radiance arriving from every direction not covered by a light.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AmbientLight {
    pub intensity: Scalar,
    pub color: [u8; 3],
}

/// Everything that fixes a path-traced frame's sampling. Preview and export both use it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PathTrace {
    pub samples: u32,
    pub bounces: u32,
    /// Upper bound on one indirect sample's contribution; zero disables it.
    pub clamp: Scalar,
    pub denoise: bool,
    pub seed: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DistantLight {
    pub direction: [Scalar; 3],
    pub intensity: Scalar,
    pub color: [u8; 3],
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct UsdInstance {
    pub source: PathBuf,
    pub prim: String,
    pub position: [Scalar; 3],
    pub rotation_x: AnimatedScalar,
    pub rotation_y: AnimatedScalar,
    pub rotation_z: AnimatedScalar,
    pub parts: Vec<RigidPart>,
    pub surfaces: Vec<LiveSurface>,
}

impl UsdInstance {
    pub(crate) fn key(&self) -> (PathBuf, String) {
        (self.source.clone(), self.prim.clone())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RigidPart {
    pub prim: String,
    pub rotation_x: AnimatedScalar,
    pub rotation_y: AnimatedScalar,
    pub rotation_z: AnimatedScalar,
}

/// A scene on the surface of a model, on the clock of the 3D scene.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LiveSurface {
    pub slot: String,
    pub role: SurfaceRole,
    pub size: [u32; 2],
    /// It has an identity of its own, see `final_key`.
    #[serde(skip)]
    pub scene: SceneLayer,
    /// For an emissive surface: emitted radiance per unit of artwork, as the camera sees it.
    #[serde(skip_serializing_if = "is_unit")]
    pub emission: Scalar,
    /// For an emissive surface: extra gain on the light it casts on the rest of the scene.
    #[serde(skip_serializing_if = "is_unit")]
    pub glow: Scalar,
}

fn is_unit(value: &Scalar) -> bool {
    f32::from(*value) == 1.
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SurfaceRole {
    /// Shown as authored. It lights nothing.
    Unlit,
    BaseColor,
    /// A screen: shown as authored times `emission`, and in a path-traced frame it lights and
    /// reflects in the scene. The rasterizer approximates it with one rect light.
    Emissive,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StudioLook {
    pub environment_rotation: AnimatedScalar,
    pub environment_intensity: AnimatedScalar,
    pub exposure: AnimatedScalar,
    pub shadow_center: [Scalar; 3],
    pub shadow_extent: Scalar,
    pub shadow_bias: Scalar,
    pub shadow_softness: Scalar,
}

/// A scene that stands upright among the models, on their clock. A pixel of it
/// is as large as `pixels_per_meter` says.
///
/// The 3D pass covers each of a pixel's four samples with it or doesn't. So
/// what is see-through comes in five steps. That is enough for the edges of
/// letters, but a smooth fade shows as rings.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ScenePlane {
    /// Its upper left corner.
    pub position: [Scalar; 3],
    #[serde(skip)]
    pub scene: SceneLayer,
}

impl Scene3d {
    pub(crate) fn validate(&self) -> Result<()> {
        ensure!(
            f32::from(self.pixels_per_meter) > 0.,
            "scene3d pixels-per-meter must be positive"
        );
        if let Some(look) = &self.studio {
            look.environment_rotation
                .range("studio environment rotation")?;
            ensure!(
                look.environment_intensity
                    .range("studio environment intensity")?[0]
                    >= 0.,
                "environment intensity must be nonnegative"
            );
            ensure!(
                look.exposure.range("studio exposure")?[1]
                    .exp2()
                    .is_finite(),
                "studio exposure exceeds the supported linear gain"
            );
            ensure!(
                f32::from(look.shadow_extent) > 0.
                    && f32::from(look.shadow_bias) >= 0.
                    && f32::from(look.shadow_softness) >= 0.,
                "invalid studio shadow extent, bias or softness"
            );
        }
        for light in &self.lights {
            ensure!(
                light.direction.iter().any(|&v| f32::from(v) != 0.)
                    && f32::from(light.intensity) >= 0.,
                "distant-light requires a nonzero direction and nonnegative intensity"
            );
        }
        for light in &self.rect_lights {
            let offset: [f32; 3] =
                std::array::from_fn(|i| f32::from(light.aim[i]) - f32::from(light.center[i]));
            ensure!(
                offset.iter().any(|&v| v != 0.)
                    && light.size.iter().all(|&v| f32::from(v) > 0.)
                    && f32::from(light.intensity) >= 0.,
                "rect-light requires an aim away from its center, a positive size and nonnegative intensity"
            );
        }
        if let Some(ambient) = &self.ambient {
            ensure!(
                f32::from(ambient.intensity) >= 0.,
                "ambient-light intensity must be nonnegative"
            );
            ensure!(
                !self.rect_lights.is_empty(),
                "ambient-light applies to a scene lit by rect-light; the studio environment lights other scenes"
            );
        }
        if let Some(trace) = &self.path_trace {
            ensure!(
                (1..=65_536).contains(&trace.samples) && trace.bounces <= 64,
                "path-trace requires 1 to 65536 samples and at most 64 bounces"
            );
            ensure!(
                f32::from(trace.clamp) >= 0.,
                "path-trace clamp must be nonnegative"
            );
            // Finished pictures are kept under a key that leaves out what the planes show.
            // Whoever lets them in here adds that to `final_key`, or an old picture shows
            // after an edit.
            ensure!(
                !self.rect_lights.is_empty() && self.lights.is_empty() && self.planes.is_empty(),
                "a path-traced scene is lit by rect-light and ambient-light and holds USD models; distant-light and planes are not yet path traced"
            );
        }
        for model in &self.models {
            ensure!(
                model.prim.starts_with('/') && !model.source.as_os_str().is_empty(),
                "usd requires a source and absolute prim path"
            );
            for channel in [&model.rotation_x, &model.rotation_y, &model.rotation_z] {
                channel.range("USD instance rotation")?;
            }
            let mut paths = HashSet::new();
            for part in &model.parts {
                ensure!(
                    part.prim.starts_with('/') && paths.insert(&part.prim),
                    "expected unique absolute USD part path: {}",
                    part.prim
                );
                for channel in [&part.rotation_x, &part.rotation_y, &part.rotation_z] {
                    channel.range("USD part rotation")?;
                }
            }
            let mut slots = HashSet::new();
            for surface in &model.surfaces {
                ensure!(
                    surface.slot.starts_with('/') && slots.insert(&surface.slot),
                    "expected unique absolute material slot: {}",
                    surface.slot
                );
                ensure!(
                    surface
                        .size
                        .iter()
                        .all(|v| (1..=crate::MAX_SURFACE_DIMENSION).contains(v)),
                    "invalid live surface dimensions"
                );
                ensure!(
                    f32::from(surface.emission) > 0. && f32::from(surface.glow) >= 0.,
                    "surface {} requires positive emission and nonnegative glow",
                    surface.slot
                );
                ensure!(
                    surface.role == SurfaceRole::Emissive
                        || (is_unit(&surface.emission) && is_unit(&surface.glow)),
                    "emission and glow apply to an emissive surface: {}",
                    surface.slot
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FrameRate, render::ncf::testing};
    use std::sync::Arc;

    fn n(value: f32) -> Scalar {
        value.try_into().unwrap()
    }

    #[test]
    fn a_path_traced_scene_declares_lights_any_renderer_can_reproduce() -> Result<()> {
        let screen = testing::source(r#"<scene width="32" height="32"/>"#)?;
        let good = Scene3d {
            pixels_per_meter: n(100.),
            rect_lights: vec![RectLight {
                center: [n(0.), n(1.), n(0.)],
                aim: [Scalar::default(); 3],
                size: [n(0.5), n(0.3)],
                intensity: n(11.),
                color: [255, 240, 220],
            }],
            ambient: Some(AmbientLight {
                intensity: n(0.05),
                color: [255; 3],
            }),
            path_trace: Some(PathTrace {
                samples: 64,
                bounces: 8,
                clamp: n(10.),
                denoise: true,
                seed: 0,
            }),
            models: vec![UsdInstance {
                source: "card.usda".into(),
                prim: "/Card".into(),
                surfaces: vec![LiveSurface {
                    slot: "/Display".into(),
                    role: SurfaceRole::Emissive,
                    size: [32; 2],
                    scene: Arc::new(screen).layer(FrameRate(24, 1)),
                    emission: n(1.),
                    glow: n(4.),
                }],
                ..Default::default()
            }],
            ..Default::default()
        };
        good.validate()?;
        let refused = |change: fn(&mut Scene3d), reason: &str| {
            let mut scene = good.clone();
            change(&mut scene);
            let error = format!("{:#}", scene.validate().unwrap_err());
            assert!(error.contains(reason), "{error}");
        };
        refused(
            |scene| scene.rect_lights[0].aim = scene.rect_lights[0].center,
            "aim away from its center",
        );
        refused(
            |scene| scene.rect_lights[0].size[0] = Scalar::default(),
            "positive size",
        );
        refused(
            |scene| scene.path_trace.as_mut().unwrap().samples = 0,
            "1 to 65536 samples",
        );
        refused(
            |scene| scene.models[0].surfaces[0].glow = n(-1.),
            "nonnegative glow",
        );
        refused(
            |scene| scene.models[0].surfaces[0].role = SurfaceRole::Unlit,
            "apply to an emissive surface",
        );
        refused(|scene| scene.rect_lights.clear(), "lit by rect-light");
        Ok(())
    }
}
