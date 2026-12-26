//! What is read from the files of a film before a frame of it is painted.
use super::meshes::{self, Meshes};
#[cfg(feature = "host-audio")]
use crate::project_watch::ProjectInputs;
use crate::{
    Project,
    media::{
        IndexedVideo,
        assets::{PreparedAnimations, SourceProfiles},
    },
};
use anyhow::Result;
#[cfg(feature = "host-audio")]
use std::path::Path;
use std::sync::Arc;

/// Every painter of the same revision shares it. Textures belong to each of
/// them.
#[derive(Default, Clone)]
pub(crate) struct PreparedAssets {
    pub(crate) animations: PreparedAnimations,
    pub(crate) profiles: SourceProfiles,
    pub(crate) meshes: Meshes,
}

impl PreparedAssets {
    /// For a film that nobody prepared anything for. `index` is a movie of it
    /// that was read already. The others get their profiles later.
    pub(crate) fn open(project: &Project, index: Option<&Arc<IndexedVideo>>) -> Result<Self> {
        let read = index.map(Arc::as_ref);
        Ok(Self {
            animations: PreparedAnimations::prepare_with_index(project, |_| None, read)?,
            profiles: index
                .map(|index| (index.profile_key(), Arc::clone(index)))
                .into_iter()
                .collect(),
            meshes: meshes::import(project, &Meshes::new(), |_| Ok(()))?,
        })
    }
}

#[cfg(feature = "host-audio")]
impl PreparedAssets {
    /// What was read for an earlier revision serves again where its file is
    /// the same.
    pub(crate) fn prepare(
        project: &Project,
        previous: Option<(&Self, &ProjectInputs)>,
        inputs: &ProjectInputs,
    ) -> Result<Self> {
        let unchanged = |path: &Path| {
            previous
                .filter(|(_, observations)| inputs.same_file(observations, path))
                .map(|(assets, _)| assets)
        };
        let animations = PreparedAnimations::prepare(project, |path| {
            unchanged(path).map(|assets| &assets.animations)
        })?;
        let profiles = previous
            .into_iter()
            .flat_map(|(assets, _)| &assets.profiles)
            .filter(|((path, _), index)| {
                unchanged(path).is_some() && index.matches_profile(path, project.fps)
            })
            .map(|(key, index)| (key.clone(), Arc::clone(index)))
            .collect();
        Ok(Self {
            profiles: animations.profiles(project, &profiles)?,
            animations,
            // A model can be made of several files, and only the first one is
            // watched.
            meshes: meshes::import(project, &Meshes::new(), |_| Ok(()))?,
        })
    }

    /// Only what a single frame needs. The rest follows with
    /// [`Self::finish_opening`].
    pub(crate) fn prepare_opening(project: &Project, frame: u32) -> Result<Self> {
        let (animations, profiles) = PreparedAnimations::opening_frame(project, frame)?;
        Ok(Self {
            animations,
            profiles,
            meshes: meshes::import(project, &Meshes::new(), |_| Ok(()))?,
        })
    }

    pub(crate) fn finish_opening(&mut self, project: &Project) -> Result<()> {
        self.animations = PreparedAnimations::prepare(project, |_| Some(&self.animations))?;
        self.profiles = self.animations.profiles(project, &self.profiles)?;
        Ok(())
    }
}
