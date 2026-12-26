//! What a film shows besides its movies: scenes, and models in 3D.
mod assets;
mod cache;
mod final_store;
mod live_surface_cache;
mod meshes;
mod spatial;
mod stats;
mod time;

pub use crate::render::channels::{AnimatedScalar, Scalar, ScalarKey, Timing};
pub(crate) use assets::PreparedAssets;
pub(crate) use cache::PaintCache;
#[cfg(all(test, feature = "cycles"))]
pub(crate) use final_store::TRACER as FINAL_TRACER;
pub(crate) use final_store::{
    FinalKey, FinalModel, FinalPicture, FinalRect, FinalRequest, FinalStore, FinalSurface,
    ProgressivePicture, StableHasher,
};
pub(crate) use meshes::{Meshes, import as import_meshes};
pub use spatial::{
    AmbientLight, DistantLight, LiveSurface, PathTrace, RectLight, RigidPart, Scene3d, ScenePlane,
    StudioLook, SurfaceRole, UsdInstance,
};
pub use stats::PaintStats;
pub(crate) use stats::grow;
pub use time::Exposure;
pub(crate) use time::SampleTime;

use crate::{project::FrameRate, render::ncf::Scene};
use std::sync::Arc;

/// What stands in a shot, over its movie or its background.
#[derive(Clone, Debug, PartialEq)]
pub enum Graphic {
    Scene(SceneLayer),
    Scene3d(Box<Scene3d>),
}

/// A scene as a layer of the film. Whatever shows it has the clock.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SceneLayer {
    pub(crate) scene: Arc<Scene>,
    /// The rate of the frames on that clock.
    pub(crate) fps: FrameRate,
    /// It is all that the output shows, and fills it.
    pub(crate) standalone: bool,
}

impl Graphic {
    pub(crate) fn as_scene(&self) -> Option<&SceneLayer> {
        match self {
            Self::Scene(layer) => Some(layer),
            Self::Scene3d(_) => None,
        }
    }

    pub(crate) fn as_scene_3d(&self) -> Option<&Scene3d> {
        match self {
            Self::Scene(_) => None,
            Self::Scene3d(scene) => Some(scene),
        }
    }

    /// The scenes that it shows, on its own or on what stands in 3D.
    pub(crate) fn scenes(&self) -> Vec<&SceneLayer> {
        match self {
            Self::Scene(layer) => vec![layer],
            Self::Scene3d(scene) => {
                let surfaces = scene.models.iter().flat_map(|model| &model.surfaces);
                surfaces
                    .map(|surface| &surface.scene)
                    .chain(scene.planes.iter().map(|plane| &plane.scene))
                    .collect()
            }
        }
    }

    pub(crate) fn scenes_mut(&mut self) -> Vec<&mut SceneLayer> {
        match self {
            Self::Scene(layer) => vec![layer],
            Self::Scene3d(scene) => {
                let surfaces = scene
                    .models
                    .iter_mut()
                    .flat_map(|model| &mut model.surfaces);
                surfaces
                    .map(|surface| &mut surface.scene)
                    .chain(scene.planes.iter_mut().map(|plane| &mut plane.scene))
                    .collect()
            }
        }
    }
}
