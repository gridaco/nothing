//! Immutable animated sources shared across the workers of one accepted edit.
use super::{IndexedVideo, animation::Animation};
use crate::{FrameRate, Project};
use anyhow::{Context, Result, ensure};
use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::Arc,
};

// An asset can be used as both a full-frame picture and a small inset.
pub(crate) type SourceProfiles = HashMap<(PathBuf, [u32; 2]), Arc<IndexedVideo>>;

#[derive(Default, Clone)]
pub(crate) struct PreparedAnimations {
    // A recorded None identifies ordinary movie footage in this revision.
    by_path: HashMap<PathBuf, Option<Arc<Animation>>>,
}

impl PreparedAnimations {
    pub(crate) fn prepare<'a>(
        project: &Project,
        accepted: impl Fn(&Path) -> Option<&'a Self>,
    ) -> Result<Self> {
        Self::prepare_with_index(project, accepted, None)
    }

    pub(crate) fn prepare_with_index<'a>(
        project: &Project,
        accepted: impl Fn(&Path) -> Option<&'a Self>,
        index: Option<&IndexedVideo>,
    ) -> Result<Self> {
        let paths: BTreeSet<&Path> = project
            .shots
            .iter()
            .filter_map(|s| s.source.as_deref())
            .chain(
                project
                    .video_clips()
                    .into_iter()
                    .map(|clip| clip.source.as_path()),
            )
            .collect();
        Self::prepare_paths(paths, accepted, index)
    }

    fn prepare_paths<'a, 'p>(
        paths: impl IntoIterator<Item = &'p Path>,
        accepted: impl Fn(&Path) -> Option<&'a Self>,
        index: Option<&IndexedVideo>,
    ) -> Result<Self> {
        let mut by_path = HashMap::new();
        for path in paths {
            // A supplied index owns the current encoded animation, even if the path was reused.
            let animation = match index.filter(|index| index.path() == path) {
                Some(index) => match &index.backend {
                    super::Backend::Animation(animation) => Some(Arc::clone(animation)),
                    super::Backend::Movie(_) => None,
                },
                None => match accepted(path).and_then(|snapshot| snapshot.by_path.get(path)) {
                    Some(accepted) => accepted.clone(),
                    None => Animation::open(path)
                        .with_context(|| format!("prepare timed source {}", path.display()))?,
                },
            };
            by_path.insert(path.to_owned(), animation);
        }
        Ok(Self { by_path })
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn opening_frame(project: &Project, frame: u32) -> Result<(Self, SourceProfiles)> {
        let request = project.request(frame)?;
        let requested: BTreeSet<_> = request
            .source
            .iter()
            .map(|path| (path, project.size))
            .chain(
                request
                    .video_layers
                    .iter()
                    .map(|layer| (&layer.source, layer.size)),
            )
            .collect();
        let paths = requested
            .iter()
            .map(|(path, _)| path.as_path())
            .collect::<BTreeSet<_>>();
        let animations = Self::prepare_paths(paths, |_| None, None)?;
        let profiles = requested
            .into_iter()
            .map(|(path, size)| {
                let index = animations
                    .profile(path, size, project.fps)
                    .with_context(|| format!("open {}", path.display()))?;
                Ok(((path.clone(), size), Arc::new(index)))
            })
            .collect::<Result<_>>()?;
        Ok((animations, profiles))
    }

    pub(crate) fn contains(&self, path: &Path) -> bool {
        self.by_path.contains_key(path)
    }

    pub(crate) fn get(&self, path: &Path) -> Option<&Arc<Animation>> {
        self.by_path.get(path).and_then(Option::as_ref)
    }

    pub(crate) fn profile(
        &self,
        path: &Path,
        size: [u32; 2],
        fps: FrameRate,
    ) -> Result<IndexedVideo> {
        match self.get(path) {
            Some(animation) => {
                IndexedVideo::from_animation(path, size[0], size[1], fps, Arc::clone(animation))
            }
            None => IndexedVideo::open_movie(path, size[0], size[1], fps),
        }
    }

    pub(crate) fn profiles(
        &self,
        project: &Project,
        existing: &SourceProfiles,
        include_layers: bool,
    ) -> Result<SourceProfiles> {
        let mut profiles = SourceProfiles::new();
        let mut add = |path: &Path, size: [u32; 2], start: u32, duration: u32| -> Result<()> {
            use std::collections::hash_map::Entry;
            let index = match profiles.entry((path.to_owned(), size)) {
                Entry::Occupied(e) => e.into_mut(),
                Entry::Vacant(e) => {
                    let index = if let Some(existing) = existing.get(e.key()) {
                        existing.clone()
                    } else {
                        Arc::new(
                            self.profile(path, size, project.fps)
                                .with_context(|| format!("open {}", path.display()))?,
                        )
                    };
                    e.insert(index)
                }
            };
            ensure!(
                start
                    .checked_add(duration)
                    .is_some_and(|end| end <= index.frame_count()),
                "trim exceeds available frames in {}",
                path.display()
            );
            Ok(())
        };
        for shot in &project.shots {
            if let Some(source) = &shot.source {
                add(source, project.size, shot.source_in, shot.duration)?;
            }
        }
        if include_layers {
            for layer in project.video_clips() {
                add(&layer.source, layer.size, layer.source_in, layer.duration)?;
            }
        }
        Ok(profiles)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{graphics::PreparedRasterAssets, media::Backend};
    use std::fs;

    #[test]
    fn a_prepared_animation_index_shares_its_encoded_source() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("clip.gif");
        let timeline = folder.path().join("composition.timeline");
        fs::write(
            &timeline,
            "composition fps 24/1 size 2x1\n[0,2) V1 clip.gif\n",
        )?;
        {
            let file = fs::File::create(&path)?;
            let mut gif = gif::Encoder::new(file, 2, 1, &[255, 0, 0, 0, 0, 255])?;
            for color in [0, 1] {
                gif.write_frame(&gif::Frame {
                    width: 2,
                    height: 1,
                    delay: 5,
                    buffer: std::borrow::Cow::Owned(vec![color; 2]),
                    ..Default::default()
                })?;
            }
        }
        let project = Project::load(&timeline)?;
        let first = IndexedVideo::open(&path, 2, 1, project.fps)?;
        let replacement = IndexedVideo::open(&path, 2, 1, project.fps)?;
        let (Backend::Animation(first_animation), Backend::Animation(replacement_animation)) =
            (&first.backend, &replacement.backend)
        else {
            anyhow::bail!("expected animated indexes");
        };
        assert!(!Arc::ptr_eq(first_animation, replacement_animation));

        fs::remove_file(&path)?;
        let pinned = PreparedRasterAssets::prepare_pinned_with_index(&project, Some(&first))?;
        assert!(Arc::ptr_eq(
            pinned.animations.get(&path).unwrap(),
            first_animation
        ));

        let replaced = PreparedAnimations::prepare_with_index(
            &project,
            |_| Some(&pinned.animations),
            Some(&replacement),
        )?;
        assert!(Arc::ptr_eq(
            replaced.get(&path).unwrap(),
            replacement_animation
        ));
        Ok(())
    }
}
