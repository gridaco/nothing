//! An edit in progress: the values it holds, and the part of a scene it leaves alone.
use super::{Scene, file::SceneFile, place::POSE_ATTRIBUTES};
use nothing_format::ncf::ExactTime;
use std::{
    collections::BTreeMap,
    ops::Range,
    path::{Path, PathBuf},
};

/// Tentative artwork values addressed by node offsets in the accepted document.
/// These offsets stay valid for the lifetime of a held revision.
#[derive(Clone, Debug, Default)]
pub(crate) struct ArtworkPatch {
    files: BTreeMap<PathBuf, FilePatch>,
}

#[derive(Clone, Debug)]
struct FilePatch {
    first: usize,
    fields: BTreeMap<usize, [Option<f64>; POSE_ATTRIBUTES.len()]>,
    geometry: BTreeMap<usize, [Option<f64>; 2]>,
    copies: BTreeMap<usize, String>,
    time: Option<ExactTime>,
}

impl ArtworkPatch {
    #[cfg(feature = "host-audio")]
    pub(crate) fn add(
        &mut self,
        file: &std::path::Path,
        byte: usize,
        top_drawable: usize,
        values: [Option<f64>; POSE_ATTRIBUTES.len()],
    ) {
        self.file_mut(file, top_drawable)
            .fields
            .insert(byte, values);
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn add_copy(&mut self, file: &Path, byte: usize, top_drawable: usize, copy: String) {
        self.file_mut(file, top_drawable).copies.insert(byte, copy);
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn add_boxed_geometry(
        &mut self,
        file: &Path,
        geometry_byte: usize,
        top_drawable: usize,
        dimensions: [Option<f64>; 2],
    ) {
        self.file_mut(file, top_drawable)
            .geometry
            .insert(geometry_byte, dimensions);
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn scope_to_time(&mut self, file: &Path, time: ExactTime) {
        if let Some(patch) = self.files.get_mut(file) {
            patch.time = Some(time);
        }
    }

    #[cfg(feature = "host-audio")]
    fn file_mut(&mut self, file: &Path, top_drawable: usize) -> &mut FilePatch {
        let file = self
            .files
            .entry(file.to_owned())
            .or_insert_with(|| FilePatch {
                first: top_drawable,
                fields: BTreeMap::new(),
                geometry: BTreeMap::new(),
                copies: BTreeMap::new(),
                time: None,
            });
        file.first = file.first.min(top_drawable);
        file
    }

    pub(super) fn copy(&self, path: &Path, byte: usize) -> Option<&str> {
        self.files.get(path)?.copies.get(&byte).map(String::as_str)
    }

    pub(super) fn affects(&self, file: &SceneFile) -> bool {
        !self.files.is_empty()
            && (self.files.contains_key(file.doc.path())
                || file
                    .references
                    .values()
                    .any(|reference| self.affects(reference)))
    }

    /// Whether it changes something in a part of a file.
    pub(super) fn touches(&self, path: &Path, part: Range<usize>) -> bool {
        self.files.get(path).is_some_and(|file| {
            file.fields.range(part.clone()).next().is_some()
                || file.geometry.range(part.clone()).next().is_some()
                || file.copies.range(part).next().is_some()
        })
    }

    fn at_time(&self, path: &Path, time: Option<&ExactTime>) -> Option<&FilePatch> {
        let file = self.files.get(path)?;
        (file.time.is_none() || file.time.as_ref() == time).then_some(file)
    }

    pub(super) fn fields(
        &self,
        path: &Path,
        byte: usize,
        time: Option<&ExactTime>,
    ) -> Option<&[Option<f64>; POSE_ATTRIBUTES.len()]> {
        self.at_time(path, time)?.fields.get(&byte)
    }

    pub(super) fn geometry(
        &self,
        path: &Path,
        byte: usize,
        time: Option<&ExactTime>,
    ) -> Option<&[Option<f64>; 2]> {
        self.at_time(path, time)?.geometry.get(&byte)
    }
}

impl Scene {
    pub(in crate::render) fn affected_by(&self, patch: &ArtworkPatch) -> bool {
        patch.affects(&self.file)
    }

    /// At a held sample time, animation in an earlier sibling can be cached
    /// too. A patched referenced scene may be reached from an earlier sibling.
    /// The ordinary static prefix already stops before any such sequence.
    pub(in crate::render) fn held_prefix(&self, patch: &ArtworkPatch) -> usize {
        if self.file.rig.is_some() || self.file.spatial {
            return 0;
        }
        if self
            .file
            .references
            .values()
            .any(|file| patch.affects(file))
        {
            return self.file.static_prefix.min(
                patch
                    .files
                    .get(self.file.doc.path())
                    .map_or(usize::MAX, |file| file.first),
            );
        }
        patch
            .files
            .get(self.file.doc.path())
            .map_or(0, |file| file.first)
    }
}
