//! What painting keeps from one frame to the next.
use super::{
    FinalStore, PreparedAssets, ProgressivePicture, live_surface_cache::LiveSurfaceCache,
    meshes::Meshes,
};
use crate::{Project, media::assets::PreparedAnimations};
use nothing_spatial::Mesh;
#[cfg(any(feature = "cycles", all(test, not(nothing_n3))))]
use nothing_spatial_wgpu::MeshBuffers;
use std::{collections::HashMap, path::PathBuf, sync::Arc};

#[derive(Default)]
pub(crate) struct PaintCache {
    pub(crate) finals: FinalStore,
    pub(crate) progressive: Option<ProgressivePicture>,
    pub(crate) animations: PreparedAnimations,
    pub(crate) live_surfaces: LiveSurfaceCache,
    pub(crate) meshes: Meshes,
    /// Content identity of prepared meshes. Holding the mesh keeps its address from being
    /// reused by a different one.
    pub(crate) mesh_hashes: HashMap<(PathBuf, String), (Arc<Mesh>, u64)>,
    #[cfg(any(feature = "cycles", all(test, not(nothing_n3))))]
    pub(crate) mesh_buffers: HashMap<(PathBuf, String), MeshBuffers>,
}

impl PaintCache {
    pub(crate) fn new(assets: &PreparedAssets) -> Self {
        Self {
            animations: assets.animations.clone(),
            meshes: assets.meshes.clone(),
            ..Self::default()
        }
    }

    /// For another painter of the same film.
    pub(crate) fn pinned_copy(&self) -> Self {
        Self {
            finals: self.finals.pinned_copy(),
            animations: self.animations.clone(),
            meshes: self.meshes.clone(),
            ..Self::default()
        }
    }

    pub(crate) fn clear_device_resources(&mut self) {
        self.progressive = None;
        #[cfg(any(feature = "cycles", all(test, not(nothing_n3))))]
        self.mesh_buffers.clear();
        self.live_surfaces.clear();
    }

    /// Let go of everything but what comes out of the film's files.
    pub(crate) fn clear_previews(&mut self) {
        *self = Self {
            animations: std::mem::take(&mut self.animations),
            meshes: std::mem::take(&mut self.meshes),
            ..Self::default()
        };
    }

    /// Go on with other models, and let go of what `project` doesn't show.
    pub(crate) fn replace_meshes(&mut self, project: &Project, meshes: Meshes) {
        self.live_surfaces.retain(|surface| {
            project
                .models()
                .any(|model| model.surfaces.contains(surface))
        });
        self.mesh_hashes.retain(|key, _| meshes.contains_key(key));
        #[cfg(any(feature = "cycles", all(test, not(nothing_n3))))]
        self.mesh_buffers.retain(|key, _| meshes.contains_key(key));
        self.meshes = meshes;
    }
}
