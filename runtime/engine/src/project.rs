//! Resolve authored NCF scenes and editorial timelines into a native render project.
use crate::font_report::AuthoredFontReport;
use crate::graphics::{Exposure, Graphic, Meshes, Scene3d, SceneLayer, UsdInstance, import_meshes};
use crate::project_watch::InputOwner;
use crate::render_policy::{ShaderRefused, into_failure};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};

mod composition;
mod damage;
mod init;
#[cfg(feature = "host-audio")]
mod markers;
mod ncf;
pub(crate) mod ncf_audio;
mod rows;
pub(crate) mod storage;
pub(crate) use composition::{INDEX, normalize, relative};
pub use composition::{read_timeline_name, rename_timeline};
pub use damage::{OccurrenceRanges, OutputDamage, ProjectDamage, RevisionChange, TimelineChange};
pub use init::init_project;
#[cfg(feature = "host-audio")]
pub(crate) use markers::MarkerDocument;
pub(crate) use ncf::preview_duration as ncf_preview_duration;
#[cfg(feature = "host-audio")]
pub(crate) use rows::MarkerOwner;
pub use rows::{
    Lane, MovedPlacement, NewRow, PictureEdit, Side, index_extent, is_media, landing_track, lane,
    leaf_name, move_placement, move_to_track, place_rows, remove_rows, reorder_placement,
    ripple_trim, roll_cut, set_track_enabled, trim_placement, trim_start,
};

/// Unsaved text of index and detail files, by the path the reader opens each at.
pub type Drafts = BTreeMap<PathBuf, std::sync::Arc<[u8]>>;

/// Runtime project together with the writable leaf definitions its indexes place.
#[derive(Clone)]
pub struct AuthoringDocument {
    pub project: Project,
    fonts: AuthoredFontReport,
    layout: crate::inspect::Layout,
    details: BTreeMap<String, DetailFile>,
    /// The movies and sounds that rows name directly, by their path from the
    /// opened folder.
    media: BTreeSet<String>,
    /// Compositions placed in the film, by their path under the opened folder.
    compositions: BTreeMap<String, CompositionFile>,
    prepared_scenes: BTreeMap<PathBuf, std::sync::Arc<crate::render::ncf::Scene>>,
    indexes: Drafts,
    pub(crate) picture_root: PathBuf,
}

/// A placed composition as its own index states it, before any use windows it.
#[derive(Clone)]
struct CompositionFile {
    /// Its index under the opened folder, and where the reader opened it.
    path: PathBuf,
    source: PathBuf,
    /// The overlay and sound tracks its index switches off.
    off: BTreeSet<String>,
    duration: u32,
    rows: Vec<crate::inspect::Placement>,
    markers: Vec<nothing_format::index::Marker>,
}

#[derive(Clone)]
struct DetailFile {
    /// Its file under the opened folder, and where the reader opened it.
    path: PathBuf,
    document: Arc<nothing_format::ncf::NcfDocument>,
}

impl AuthoringDocument {
    /// Validate and resolve an optional unsaved detail in the context of every placement.
    pub fn load(path: &Path, candidate: Option<(&str, &[u8])>) -> Result<Self> {
        Self::load_observed(path, candidate, None, None, &mut |_, _| {})
    }

    /// Open a standalone NCF scene with a separate picture sampling grid.
    pub fn load_at_rate(path: &Path, rate: FrameRate) -> Result<Self> {
        Self::load_with_sampling_rate(path, None, None, Some(rate), None, &mut |_, _| {}, None)
    }

    /// Inspect authored font requests, including scenes on disabled tracks.
    pub fn font_report(&self) -> Result<&crate::FontReport> {
        self.fonts.report()
    }

    /// Report each direct input before consulting it.
    pub(crate) fn load_observed(
        path: &Path,
        detail: Option<(&str, &[u8])>,
        drafts: Option<&Drafts>,
        previous: Option<&Self>,
        observe: &mut dyn FnMut(&Path, InputOwner),
    ) -> Result<Self> {
        Self::load_with_sampling_rate(path, detail, drafts, None, previous, observe, None)
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn load_opening(
        path: &Path,
        observe: &mut dyn FnMut(&Path, InputOwner),
        opening: &mut crate::render::ncf::OpeningMedia,
    ) -> Result<Self> {
        Self::load_with_sampling_rate(path, None, None, None, None, observe, Some(opening))
    }

    fn load_with_sampling_rate(
        path: &Path,
        detail: Option<(&str, &[u8])>,
        drafts: Option<&Drafts>,
        rate: Option<FrameRate>,
        previous: Option<&Self>,
        observe: &mut dyn FnMut(&Path, InputOwner),
        opening: Option<&mut crate::render::ncf::OpeningMedia>,
    ) -> Result<Self> {
        let path = Project::entry_path(path);
        ensure!(
            rate.is_none() || Project::is_ncf(&path),
            "an independent sampling rate requires a standalone .nothing scene"
        );
        observe(&path, InputOwner::Authoring);
        ensure!(
            Project::is_editable(&path),
            "open a composition.timeline or .nothing scene, got {}",
            path.display()
        );
        let disk_bytes;
        let bytes = if let Some(bytes) = drafts.and_then(|drafts| drafts.get(&path)) {
            &**bytes
        } else {
            crate::media::probe::check_regular_file(&path)?;
            disk_bytes =
                std::fs::read(&path).with_context(|| format!("read {}", path.display()))?;
            &disk_bytes
        };
        let base = path.parent().context("project needs a parent directory")?;
        let mut document = if Project::is_composition(&path) {
            composition::read_in(
                base,
                bytes,
                drafts,
                detail,
                &mut |path| observe(path, InputOwner::Authoring),
                None,
                previous,
                opening,
            )?
        } else {
            ncf::standalone_in(&path, bytes, detail, drafts, rate, observe, None, opening)?
        };
        document.project = document.project.resolve_inputs(base, observe)?;
        Ok(document)
    }

    pub(crate) fn standalone_scene(&self) -> Option<&nothing_format::ncf::NcfDocument> {
        self.indexes
            .is_empty()
            .then(|| {
                self.details
                    .values()
                    .next()
                    .map(|detail| detail.document.as_ref())
            })
            .flatten()
    }

    pub(crate) fn picture_source(
        &self,
        source: &crate::render_snapshot::SnapshotSource,
        observe_new_scene: Option<&mut dyn FnMut(&Path, InputOwner)>,
    ) -> Result<(
        Project,
        Option<nothing_format::ncf::ExactTime>,
        Option<[f64; 2]>,
    )> {
        use crate::render_snapshot::SnapshotSource;
        let root = &self.picture_root;
        let standalone = self.standalone_scene();
        let (mut project, end, viewport) = match source {
            SnapshotSource::Project => (
                self.project.clone(),
                standalone.map(|doc| doc.duration()).transpose()?.flatten(),
                standalone.map(|doc| doc.viewport()).transpose()?.flatten(),
            ),
            SnapshotSource::Scene(relative) => {
                let path = normalize(&root.join(relative));
                ensure!(
                    Project::is_ncf(&path),
                    "expected a .nothing scene: {}",
                    path.display()
                );
                if let Some(doc) = standalone.filter(|doc| doc.path() == path) {
                    (self.project.clone(), doc.duration()?, doc.viewport()?)
                } else if let Some(scene) = self.prepared_scenes.get(&path).cloned().or_else(|| {
                    self.prepared_scenes
                        .values()
                        .find_map(|scene| scene.reference_scene(&path))
                }) {
                    (
                        ncf::captured_picture(&scene)?,
                        scene.document().duration()?,
                        scene.document().viewport()?,
                    )
                } else {
                    let observe = observe_new_scene.with_context(|| {
                        format!(
                            "scene was outside the accepted project revision: {}",
                            path.display()
                        )
                    })?;
                    observe(&path, InputOwner::Authoring);
                    let bytes =
                        std::fs::read(&path).with_context(|| format!("read {}", path.display()))?;
                    let scene = ncf::standalone_in(
                        &path,
                        &bytes,
                        None,
                        None,
                        None,
                        observe,
                        Some(root),
                        None,
                    )?;
                    let doc = &scene
                        .details
                        .values()
                        .next()
                        .context("standalone scene has no document")?
                        .document;
                    let base = path.parent().context("scene needs a parent directory")?;
                    (
                        scene.project.resolve_inputs(base, observe)?,
                        doc.duration()?,
                        doc.viewport()?,
                    )
                }
            }
            SnapshotSource::Composition(relative) => {
                let mut path = normalize(&root.join(relative));
                if !Project::is_composition(&path) {
                    path.push(composition::INDEX);
                }
                let base = path
                    .parent()
                    .context("composition needs a parent directory")?;
                let bytes = self.indexes.get(&path).with_context(|| {
                    format!(
                        "composition is outside the accepted project: {}",
                        path.display()
                    )
                })?;
                let child = composition::read_in(
                    base,
                    bytes,
                    Some(&self.indexes),
                    None,
                    &mut |_| {},
                    Some(self),
                    None,
                    None,
                )?;
                (
                    child.project.resolve_inputs(base, &mut |_, _| {})?,
                    None,
                    None,
                )
            }
        };
        project.allow_shaders = self.project.allow_shaders;
        Ok((project, end, viewport))
    }

    /// Whether the opened timeline leaves a track switched on.
    pub fn root_track_enabled(&self, track: &str) -> Option<bool> {
        Some(!self.layout.off.contains(track))
    }

    /// The index of each composition placed in the film, as the reader opened it.
    pub(crate) fn nested_indexes(&self) -> impl Iterator<Item = &Path> {
        self.compositions.values().map(|file| file.source.as_path())
    }

    /// The file of each leaf the indexes place, as the reader opened it.
    pub(crate) fn detail_sources(&self) -> impl Iterator<Item = &Path> {
        self.details.values().map(|file| file.document.path())
    }

    /// The file of one leaf, by its definition key.
    pub(crate) fn detail_source(&self, key: &str) -> Option<&Path> {
        Some(self.details.get(key)?.document.path())
    }

    /// The index of one placed composition, by its definition key.
    pub(crate) fn composition_index(&self, key: &str) -> Option<&Path> {
        Some(self.compositions.get(key)?.source.as_path())
    }

    /// Whether the index of one placed composition leaves a track switched on.
    pub(crate) fn composition_track_enabled(&self, key: &str, track: &str) -> Option<bool> {
        Some(!self.compositions.get(key)?.off.contains(track))
    }

    pub fn detail_ids(&self) -> impl Iterator<Item = &str> {
        self.details.keys().map(String::as_str)
    }

    /// The canonical editable source shared by all uses of a Nothing scene.
    pub fn ncf_source(&self, id: &str) -> Option<&nothing_format::ncf::NcfDocument> {
        Some(&self.details.get(id)?.document)
    }

    /// The CLI and the player inspect the same accepted edit without opening a render device.
    pub fn inspection(&self) -> Result<crate::inspect::Inspection> {
        use crate::inspect::{Definition, Inspection, Layout};
        let Layout {
            name,
            placements,
            markers,
            ..
        } = &self.layout;
        let mut definitions = self
            .details
            .iter()
            .map(|(id, file)| {
                // The source can extend beyond the addressable frame grid even when its use fits.
                let duration = ncf_preview_duration(&file.document, self.project.fps)
                    .ok()
                    .flatten();
                (
                    id.clone(),
                    Definition::ncf(&file.path, &file.document, duration),
                )
            })
            .collect::<BTreeMap<_, _>>();
        for key in &self.media {
            definitions.insert(key.clone(), Definition::media(key));
        }
        for (id, file) in &self.compositions {
            let definition =
                Definition::composition(&file.path, file.duration, &file.rows, &file.markers);
            definitions.insert(id.clone(), definition);
        }
        let mut inspection = Inspection {
            name: name.clone(),
            fps: self.project.fps,
            duration: self.project.duration()?,
            font_report: self.font_report()?.clone(),
            placements: placements.clone(),
            definitions,
            marker_occurrences: vec![],
            ruler_markers: markers.clone(),
        };
        inspection.marker_occurrences = inspection.resolve_markers("");
        Ok(inspection)
    }

    /// Paths of the placed leaf definitions, from the opened folder.
    pub fn detail_files(&self) -> BTreeMap<&str, &Path> {
        self.details
            .iter()
            .map(|(id, file)| (id.as_str(), file.path.as_path()))
            .collect()
    }

    /// CPU preflight of dependencies for an authored edit. Shader compilation uses the render device.
    pub fn validate_assets(&self) -> Result<()> {
        let mut checked = BTreeSet::new();
        for layer in self.project.scenes() {
            if checked.insert(Arc::as_ptr(&layer.scene)) {
                layer.scene.validate_fonts()?;
            }
        }
        crate::media::assets::PreparedAnimations::prepare(&self.project, |_| None)?
            .profiles(&self.project, &Default::default())?;
        crate::export::AudioSourceLengths::default().validate(&self.project.audio)?;
        import_meshes(&self.project, &Meshes::new(), |_| Ok(()))?;
        Ok(())
    }
}

pub(crate) fn load_font_report(path: &Path) -> Result<crate::FontReport> {
    use crate::{font_report::FontReportBuilder, render::ncf::AuthoredFonts};
    use nothing_format::fonts::FontBindings;

    let entry = Project::entry_path(path);
    let root = entry.parent().context("project needs a parent directory")?;
    let sources = if Project::is_composition(&entry) {
        let bytes = std::fs::read(&entry).with_context(|| format!("read {}", entry.display()))?;
        composition::font_roots(root, &bytes)?
    } else {
        ensure!(
            Project::is_ncf(&entry),
            "open a composition.timeline or .nothing scene, got {}",
            entry.display()
        );
        BTreeSet::from([entry.clone()])
    };
    // An empty film uses no NCF source and does not consult the font manifest.
    if sources.is_empty() {
        return Ok(crate::FontReport::default());
    }
    let fonts = AuthoredFonts::new(Arc::new(FontBindings::load(root, &mut |_| {})?))?;
    let mut report = FontReportBuilder::new(root);
    let mut load = |path: &Path| rows::read_ncf_source(&normalize(path), None, None);
    for source in sources {
        if !report.has_visited(&source) {
            fonts.collect(load(&source)?, &mut load, &mut report)?;
        }
    }
    Ok(report.finish())
}

/// Exact rational frames per second: numerator and denominator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct FrameRate(pub u32, pub u32);

impl FrameRate {
    /// Invert the exporter's nearest-sample boundaries for a validated,
    /// nonempty project. The end of playback parks on its final picture.
    pub fn frame_at_sample(self, sample: u64, duration: u32) -> u32 {
        let numerator = u128::from(sample) * u128::from(self.0) + u128::from((self.0 - 1) / 2);
        let divisor = u128::from(crate::export::SAMPLE_RATE) * u128::from(self.1);
        (numerator / divisor).min(u128::from(duration - 1)) as u32
    }
}

/// What a film shows and plays, with everything that its files place in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub size: [u32; 2],
    pub fps: FrameRate,
    pub shots: Vec<Shot>,
    /// Scenes above the shots in paint order, with nested V2 below the enclosing V2.
    pub overlays: Vec<GraphicsPlacement>,
    pub audio: Vec<crate::export::AudioClip>,
    /// One shutter for the whole film. No file can ask for it yet.
    pub exposure: Option<Exposure>,
    /// Whether the shaders that its scenes link may run. They are programs, so
    /// this is up to whoever opens the project, and never written in it.
    pub allow_shaders: bool,
}

/// A scene above the shots.
#[derive(Clone, Debug, PartialEq)]
pub struct GraphicsPlacement {
    pub detail: String,
    pub start: u32,
    pub duration: u32,
    /// The frame of the scene's own clock shown at the placement's first frame.
    pub inpoint: u32,
    pub enabled: bool,
    pub scene: SceneLayer,
}

impl GraphicsPlacement {
    /// The scene's clock at a film frame inside the placement.
    pub(crate) fn local_frame(&self, frame: u32) -> Option<u32> {
        frame
            .checked_sub(self.start)
            .filter(|&age| age < self.duration)
            .map(|age| age + self.inpoint)
    }
}

/// A stretch of the film with either a movie or a background, and what stands
/// over that.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    pub cameras: Vec<crate::camera::Camera>,
    pub camera: Option<String>,
    pub camera_cuts: Vec<crate::camera::CameraCut>,
    pub name: Option<String>,
    pub source: Option<PathBuf>,
    pub source_in: u32,
    pub duration: u32,
    /// The frame of the shot's own clock shown at its first frame. Its scene and
    /// its movie both read it. Camera cuts stay in placement frames.
    pub inpoint: u32,
    pub background: Option<Background>,
    pub graphic: Option<Graphic>,
}

impl Shot {
    /// Black for so many frames. Every shot starts from here.
    pub fn black(duration: u32) -> Self {
        Self::colored(duration, [0; 3])
    }

    /// One color for so many frames.
    pub fn colored(duration: u32, color: [u8; 3]) -> Self {
        Self {
            cameras: vec![],
            camera: None,
            camera_cuts: vec![],
            name: None,
            source: None,
            source_in: 0,
            duration,
            inpoint: 0,
            background: Some(Background {
                color,
                grain: 0,
                seed: 0,
            }),
            graphic: None,
        }
    }

    pub(crate) fn scene_3d(&self) -> Option<&Scene3d> {
        self.graphic.as_ref()?.as_scene_3d()
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Background {
    /// Opaque sRGB color.
    pub color: [u8; 3],
    /// Amplitude of stationary grain in 8-bit sRGB levels.
    pub grain: u8,
    pub seed: u32,
}

impl Project {
    /// These shots one after the other, with nothing above them and no sound.
    pub fn of(size: [u32; 2], fps: FrameRate, shots: Vec<Shot>) -> Self {
        Self {
            size,
            fps,
            shots,
            overlays: vec![],
            audio: vec![],
            exposure: None,
            allow_shaders: false,
        }
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn ncf_has_reference(&self, path: &Path) -> bool {
        self.scenes()
            .any(|layer| layer.scene.references_artwork(path))
    }

    /// A folder opens through its composition index.
    pub(crate) fn entry_path(path: &Path) -> PathBuf {
        // One spelling for every path of a film: a row's `..` is resolved in
        // the text, so the opened index is as well.
        if path.is_dir() {
            composition::normalize(&path.join(composition::INDEX))
        } else if Self::is_editable(path) {
            composition::normalize(path)
        } else {
            path.to_owned()
        }
    }

    pub(crate) fn is_composition(path: &Path) -> bool {
        path.file_name()
            .is_some_and(|name| name == composition::INDEX)
    }

    pub(crate) fn is_ncf(path: &Path) -> bool {
        path.extension()
            .is_some_and(|extension| extension == "nothing")
    }

    pub(crate) fn is_editable(path: &Path) -> bool {
        Self::is_composition(path) || Self::is_ncf(path)
    }

    pub fn load(path: &Path) -> Result<Self> {
        Ok(AuthoringDocument::load(path, None)?.project)
    }

    /// Open a standalone NCF scene with a separate picture sampling grid.
    pub fn load_at_rate(path: &Path, rate: FrameRate) -> Result<Self> {
        Ok(AuthoringDocument::load_at_rate(path, rate)?.project)
    }

    pub fn duration(&self) -> Result<u32> {
        self.shots.iter().try_fold(0u32, |end, s| {
            end.checked_add(s.duration).context("timeline too long")
        })
    }

    /// The files of the shaders that its scenes link.
    pub fn shader_files(&self) -> BTreeSet<&Path> {
        self.scenes()
            .flat_map(|layer| layer.scene.shader_files())
            .collect()
    }

    /// Fail if a shader may not run that some frame could need. Painting such
    /// a frame would fail as well, but only then.
    pub fn check_shaders(&self) -> Result<()> {
        if self.allow_shaders {
            return Ok(());
        }
        let files = self.shader_files();
        let Some(file) = files.first() else {
            return Ok(());
        };
        let refused = ShaderRefused(file.to_path_buf());
        Err(into_failure(refused.into(), "shader_refused", "open"))
    }

    /// Every scene that it shows, also those on models in 3D and those of
    /// overlays that are switched off.
    pub(crate) fn scenes(&self) -> impl Iterator<Item = &SceneLayer> {
        self.shots
            .iter()
            .filter_map(|shot| shot.graphic.as_ref())
            .flat_map(Graphic::scenes)
            .chain(self.overlays.iter().map(|overlay| &overlay.scene))
    }

    pub(crate) fn scenes_mut(&mut self) -> impl Iterator<Item = &mut SceneLayer> {
        self.shots
            .iter_mut()
            .filter_map(|shot| shot.graphic.as_mut())
            .flat_map(Graphic::scenes_mut)
            .chain(self.overlays.iter_mut().map(|overlay| &mut overlay.scene))
    }

    pub(crate) fn models(&self) -> impl Iterator<Item = &UsdInstance> {
        self.shots
            .iter()
            .filter_map(Shot::scene_3d)
            .flat_map(|scene| &scene.models)
    }

    fn resolve_inputs(
        mut self,
        base: &Path,
        observe: &mut dyn FnMut(&Path, InputOwner),
    ) -> Result<Self> {
        let mut resolve = |path: &mut PathBuf, owner| {
            *path = normalize(&base.join(&*path));
            observe(path, owner);
        };
        for (index, shot) in self.shots.iter_mut().enumerate() {
            let owner = InputOwner::Shot(index);
            if let Some(path) = &mut shot.source {
                resolve(path, owner);
            }
            if let Some(Graphic::Scene3d(scene)) = &mut shot.graphic {
                for model in &mut scene.models {
                    resolve(&mut model.source, owner);
                }
            }
        }
        for (index, clip) in self.audio.iter_mut().enumerate() {
            resolve(&mut clip.source, InputOwner::Audio(index));
        }
        self.validate()?;
        Ok(self)
    }

    pub(crate) fn validate(&self) -> Result<()> {
        ensure!(
            self.size
                .iter()
                .all(|v| (1..=crate::MAX_SURFACE_DIMENSION).contains(v)),
            "invalid output dimensions"
        );
        ensure!(
            self.fps.0 > 0
                && self.fps.1 > 0
                && u64::from(self.fps.0) <= 240 * u64::from(self.fps.1),
            "expected a positive frame rate up to 240 fps"
        );
        ensure!(!self.shots.is_empty(), "project has no shots");
        let end = self.duration()?;
        for shot in &self.shots {
            ensure!(shot.duration > 0, "shot duration must be positive");
            shot.validate_cameras()?;
            ensure!(
                shot.source.is_some() != shot.background.is_some(),
                "shot requires exactly one of source or background"
            );
            ensure!(
                shot.source.is_some() || shot.source_in == 0,
                "source_in requires a media source"
            );
            shot.source_in
                .checked_add(shot.inpoint)
                .and_then(|first| first.checked_add(shot.duration))
                .context("source range overflow")?;
            if let Some(scene) = shot.scene_3d() {
                scene.validate()?;
            }
        }
        for p in &self.overlays {
            ensure!(
                p.duration > 0 && p.start.checked_add(p.duration).is_some_and(|v| v <= end),
                "graphics placement {} exceeds project duration",
                p.detail
            );
        }
        if let Some(exposure) = self.exposure {
            exposure.validate()?;
        }
        crate::export::validate_audio(&self.audio, self.fps, end)
    }
}
