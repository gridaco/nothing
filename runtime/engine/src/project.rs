//! Resolve authored NCF scenes and editorial timelines into a native render project.
use crate::font_report::AuthoredFontReport;
use crate::graphics::{Content, Graphic, VideoClip};
use crate::project_watch::InputOwner;
use crate::render_policy::{ShaderRefused, into_failure};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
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
            let mut definition = Definition::graphics(Path::new(key), &[]);
            definition.source = Some(key.into());
            definitions.insert(key.clone(), definition);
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
        for layer in self.project.graphic_scopes().flatten() {
            if let Content::Ncf { scene, .. } = &layer.content
                && checked.insert(Arc::as_ptr(scene))
            {
                scene.validate_fonts()?;
            }
        }
        crate::media::assets::PreparedAnimations::prepare(&self.project, |_| None)?.profiles(
            &self.project,
            &Default::default(),
            true,
        )?;
        crate::export::AudioSourceLengths::default().validate(&self.project.audio)?;
        preflight_title(&self.project, None)?;
        crate::graphics::validate_document_artwork(&self.project)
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

/// Exact rational frames per second, stored as [numerator, denominator] in this fixture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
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

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub size: [u32; 2],
    pub fps: FrameRate,
    pub shots: Vec<Shot>,
    /// Graphics placements in paint order, with nested V2 below the enclosing V2.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overlays: Vec<GraphicsPlacement>,
    #[serde(default, skip_serializing_if = "Title::is_absent")]
    pub title: Title,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio: Vec<crate::export::AudioClip>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub graphics: Vec<crate::graphics::Graphic>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exposure: Option<crate::graphics::Exposure>,
    /// Whether the shaders that its scenes link may run. They are programs, so
    /// this is up to whoever opens the project, and never written in it.
    #[serde(skip)]
    pub allow_shaders: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GraphicsPlacement {
    pub detail: String,
    pub start: u32,
    pub duration: u32,
    /// The frame of the artwork's own clock shown at the placement's first frame.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub inpoint: u32,
    #[serde(default = "default_enabled", skip_serializing_if = "is_enabled")]
    pub enabled: bool,
    pub graphics: Vec<Graphic>,
}

fn default_enabled() -> bool {
    true
}

fn is_enabled(enabled: &bool) -> bool {
    *enabled
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}

impl GraphicsPlacement {
    /// The artwork clock at a film frame inside the placement.
    pub(crate) fn local_frame(&self, frame: u32) -> Option<u32> {
        frame
            .checked_sub(self.start)
            .filter(|&age| age < self.duration)
            .map(|age| age + self.inpoint)
    }

    /// The first artwork frame the placement no longer shows.
    pub(crate) fn clock_end(&self) -> u32 {
        self.inpoint.saturating_add(self.duration)
    }
}

impl Shot {
    /// The first artwork frame the placement no longer shows.
    pub(crate) fn clock_end(&self) -> u32 {
        self.inpoint.saturating_add(self.duration)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shot {
    #[serde(default)]
    pub cameras: Vec<crate::camera::Camera>,
    #[serde(default)]
    pub camera: Option<String>,
    #[serde(default)]
    pub camera_cuts: Vec<crate::camera::CameraCut>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub source: Option<PathBuf>,
    #[serde(default)]
    pub source_in: u32,
    pub duration: u32,
    /// The frame of the shot's own clock shown at its first frame. Artwork and
    /// footage both read it. Camera cuts stay in placement frames.
    #[serde(default)]
    pub inpoint: u32,
    #[serde(default)]
    pub background: Option<Background>,
    /// Shot-local graphics paint above the base and below project-wide graphics.
    #[serde(default)]
    pub graphics: Vec<Graphic>,
}

impl Serialize for Shot {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut shot = serializer.serialize_map(None)?;
        if !self.cameras.is_empty() {
            shot.serialize_entry("cameras", &self.cameras)?;
        }
        if let Some(camera) = &self.camera {
            shot.serialize_entry("camera", camera)?;
        }
        if !self.camera_cuts.is_empty() {
            shot.serialize_entry("camera_cuts", &self.camera_cuts)?;
        }
        if let Some(name) = &self.name {
            shot.serialize_entry("name", name)?;
        }
        if let Some(source) = &self.source {
            shot.serialize_entry("source", source)?;
            // Media sessions can address a zero trim through its existing JSON pointer.
            shot.serialize_entry("source_in", &self.source_in)?;
        }
        shot.serialize_entry("duration", &self.duration)?;
        if self.inpoint != 0 {
            shot.serialize_entry("inpoint", &self.inpoint)?;
        }
        if let Some(background) = &self.background {
            shot.serialize_entry("background", background)?;
        }
        if !self.graphics.is_empty() {
            shot.serialize_entry("graphics", &self.graphics)?;
        }
        shot.end()
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Background {
    /// Opaque sRGB color.
    pub color: [u8; 3],
    /// Amplitude of stationary grain in 8-bit sRGB levels.
    #[serde(default)]
    pub grain: u8,
    #[serde(default)]
    pub seed: u32,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Backplate {
    /// Horizontal and vertical pixels around the measured line block.
    pub padding: [u16; 2],
    pub rgba: [u8; 4],
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Title {
    pub text: String,
    pub font: PathBuf,
    pub font_size: u32,
    pub width: u32,
    pub position: [i32; 2],
    pub start: u32,
    pub fade_frames: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backplate: Option<Backplate>,
}

impl Default for Title {
    fn default() -> Self {
        Self {
            text: String::new(),
            font: PathBuf::new(),
            font_size: 16,
            width: 1,
            position: [0, 0],
            start: 0,
            fade_frames: 0,
            backplate: None,
        }
    }
}

impl Title {
    fn is_absent(&self) -> bool {
        self == &Self::default()
    }
}

/// A parent span gates placement, while a video's own start is measured on its
/// owning shot or project clock. None visits all assets, including hidden ones.
pub(crate) fn collect_video_clips<'a>(
    layers: &'a [Graphic],
    frame: Option<u32>,
    clips: &mut Vec<&'a VideoClip>,
) {
    for layer in layers {
        let local = match frame {
            Some(parent) => match layer.local_frame(parent) {
                Some(local) => Some(local),
                None => continue,
            },
            None => None,
        };
        match &layer.content {
            Content::Video(clip) => clips.push(clip),
            Content::Scene3d(scene) => {
                for surface in scene.models.iter().flat_map(|m| &m.surfaces) {
                    collect_video_clips(&surface.layers, local, clips);
                }
            }
            Content::Group { children } | Content::TransformGroup { children } => {
                collect_video_clips(children, local, clips)
            }
            _ => {}
        }
    }
}

impl Project {
    #[cfg(feature = "host-audio")]
    pub(crate) fn ncf_has_reference(&self, path: &Path) -> bool {
        fn references(layers: &[Graphic], path: &Path) -> bool {
            layers.iter().any(|layer| match &layer.content {
                Content::Ncf { scene, .. } => scene.references_artwork(path),
                Content::Group { children } | Content::TransformGroup { children } => {
                    references(children, path)
                }
                _ => false,
            })
        }

        references(&self.graphics, path)
            || self
                .shots
                .iter()
                .any(|shot| references(&shot.graphics, path))
            || self
                .overlays
                .iter()
                .any(|overlay| references(&overlay.graphics, path))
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

    /// Load a native renderer study from its private JSON representation.
    #[cfg(test)]
    pub(crate) fn load_fixture(path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
        let project: Self = serde_json::from_slice(&bytes)
            .with_context(|| format!("read native fixture {}", path.display()))?;
        project.resolved(path.parent().context("fixture needs a parent directory")?)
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
        fn collect<'a>(layers: &'a [Graphic], files: &mut BTreeSet<&'a Path>) {
            for layer in layers {
                match &layer.content {
                    Content::Ncf { scene, .. } => files.extend(scene.shader_files()),
                    Content::Group { children } | Content::TransformGroup { children } => {
                        collect(children, files);
                    }
                    Content::Scene3d(scene) => {
                        for surface in scene.models.iter().flat_map(|model| &model.surfaces) {
                            collect(&surface.layers, files);
                        }
                    }
                    _ => {}
                }
            }
        }
        let mut files = BTreeSet::new();
        for layers in self.graphic_scopes() {
            collect(layers, &mut files);
        }
        files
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

    pub(crate) fn graphic_scopes(&self) -> impl Iterator<Item = &[Graphic]> {
        self.local_graphic_scopes()
            .map(|(layers, _)| layers)
            .chain(std::iter::once(self.graphics.as_slice()))
    }

    pub(crate) fn local_graphic_scopes(&self) -> impl Iterator<Item = (&[Graphic], u32)> {
        self.shots
            .iter()
            .map(|s| (s.graphics.as_slice(), s.clock_end()))
            .chain(
                self.overlays
                    .iter()
                    .map(|p| (p.graphics.as_slice(), p.clock_end())),
            )
    }

    pub(crate) fn graphic_scopes_mut(&mut self) -> impl Iterator<Item = &mut [Graphic]> {
        self.shots
            .iter_mut()
            .map(|s| s.graphics.as_mut_slice())
            .chain(self.overlays.iter_mut().map(|p| p.graphics.as_mut_slice()))
            .chain(std::iter::once(self.graphics.as_mut_slice()))
    }

    pub(crate) fn video_clips(&self) -> Vec<&VideoClip> {
        let mut clips = Vec::new();
        for layers in self.graphic_scopes() {
            collect_video_clips(layers, None, &mut clips);
        }
        clips
    }

    #[cfg(test)]
    pub(crate) fn resolved(self, base: &Path) -> Result<Self> {
        self.resolve_inputs(base, &mut |_, _| {})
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
        let edit = &mut self;
        for (index, shot) in edit.shots.iter_mut().enumerate() {
            let owner = InputOwner::Shot(index);
            if let Some(path) = &mut shot.source {
                resolve(path, owner);
            }
            crate::graphics::resolve(&mut shot.graphics, &mut |path| resolve(path, owner));
        }
        for (index, overlay) in edit.overlays.iter_mut().enumerate() {
            crate::graphics::resolve(&mut overlay.graphics, &mut |path| {
                resolve(path, InputOwner::Overlay(index))
            });
        }
        if !edit.title.font.as_os_str().is_empty() {
            resolve(&mut edit.title.font, InputOwner::ProjectPicture);
        }
        crate::graphics::resolve(&mut edit.graphics, &mut |path| {
            resolve(path, InputOwner::ProjectPicture)
        });
        for (index, clip) in edit.audio.iter_mut().enumerate() {
            resolve(&mut clip.source, InputOwner::Audio(index));
        }
        edit.validate()?;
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
            ensure!(
                shot.source.is_some() || crate::graphics::history_depth(&shot.graphics, None) == 0,
                "source history requires a V1 shot with a media source"
            );
        }
        ensure!(
            crate::graphics::history_depth(&self.graphics, None) == 0,
            "place source history on the V1 media shot that owns the source"
        );
        ensure!(
            !crate::camera::contains_scene3d(&self.graphics),
            "scene3d requires a V1 picture placement with a perspective camera"
        );
        for p in &self.overlays {
            ensure!(
                !crate::camera::contains_scene3d(&p.graphics),
                "scene3d requires a V1 picture placement with a perspective camera"
            );
            ensure!(
                p.duration > 0 && p.start.checked_add(p.duration).is_some_and(|v| v <= end),
                "graphics placement {} exceeds project duration",
                p.detail
            );
            ensure!(
                !crate::graphics::uses_footage(&p.graphics),
                "graphics placement {} has no primary footage; use a video layer",
                p.detail
            );
        }
        for (layers, duration) in self.local_graphic_scopes() {
            crate::graphics::validate(layers, duration)?;
        }
        ensure!(
            (1..=crate::MAX_SURFACE_DIMENSION).contains(&self.title.width),
            "invalid paragraph width"
        );
        ensure!(
            (1..=512).contains(&self.title.font_size),
            "invalid font size"
        );
        crate::graphics::validate(&self.graphics, end)?;
        if let Some(exposure) = self.exposure {
            exposure.validate()?;
        }
        crate::export::validate_audio(&self.audio, self.fps, end)
    }
}

pub(crate) fn preflight_title(edit: &Project, old: Option<&Project>) -> Result<()> {
    if old.is_none_or(|p| {
        p.title.text != edit.title.text
            || p.title.font != edit.title.font
            || p.title.width != edit.title.width
            || p.title.font_size != edit.title.font_size
            || p.title.backplate != edit.title.backplate
    }) {
        crate::render::text::paint_project_title(&edit.title)?;
    }
    Ok(())
}
