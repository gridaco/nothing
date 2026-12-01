//! Provisional fixture input. Its file representation stops at this module.
use crate::graphics::{Content, Graphic, VideoClip};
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
#[cfg(feature = "host-audio")]
pub(crate) use markers::MarkerDocument;
mod rows;
#[cfg(feature = "host-audio")]
pub(crate) use rows::MarkerOwner;
#[cfg(feature = "host-audio")]
pub(crate) mod text_patch;
pub(crate) mod transform_patch;

use crate::project_watch::InputOwner;
pub(crate) use composition::{INDEX, normalize, relative};
const LEGACY_INDEX: &str = "composition.n4";
pub use damage::{OccurrenceRanges, OutputDamage, ProjectDamage, RevisionChange, TimelineChange};
pub use init::init_project;
pub(crate) use n4_format::xml::authored as artwork;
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
    layout: crate::inspect::Layout,
    details: BTreeMap<String, DetailFile>,
    /// The movies and sounds that rows name directly, by their path from the
    /// opened folder.
    media: BTreeSet<String>,
    /// Compositions placed in the film, by their path under the opened folder.
    compositions: BTreeMap<String, CompositionFile>,
}

/// A candidate whose authored change is limited to 2D pose fields. Creating
/// one verifies that the accepted topology and asset references still apply.
pub(crate) struct TransformedArtwork(AuthoringDocument);

impl TransformedArtwork {
    pub(crate) fn into_document(self) -> AuthoringDocument {
        self.0
    }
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
    markers: Vec<n4_format::index::Marker>,
}

#[derive(Clone)]
struct DetailFile {
    /// Its file under the opened folder, and where the reader opened it.
    path: PathBuf,
    source: PathBuf,
    kind: Detail,
    authored: Arc<serde_json::Value>,
}

#[derive(Clone)]
enum Detail {
    Shot(usize),
    Overlay,
    Audio,
    /// A picture file placed only in rows that no use in the opened film shows.
    Hidden,
}

impl AuthoringDocument {
    /// Validate and resolve an optional unsaved detail in the context of every placement.
    pub fn load(path: &Path, candidate: Option<(&str, &[u8])>) -> Result<Self> {
        Self::load_observed(path, candidate, None, &mut |_, _| {})
    }

    /// Report each direct input before consulting it, including missing detail alternatives.
    pub(crate) fn load_observed(
        path: &Path,
        detail: Option<(&str, &[u8])>,
        drafts: Option<&Drafts>,
        observe: &mut dyn FnMut(&Path, InputOwner),
    ) -> Result<Self> {
        let path = Project::entry_path(path);
        observe(&path, InputOwner::Authoring);
        let legacy_index = path.with_file_name(LEGACY_INDEX);
        ensure!(
            path != legacy_index
                && (!Project::is_composition(&path) || path.is_file() || !legacy_index.is_file()),
            "{} uses the retired {LEGACY_INDEX} filename; run python3 format/migrations/rename-timelines.py FILM_FOLDER",
            legacy_index.display()
        );
        // A film made before composition folders has a master beside its details.
        let master = path.with_file_name("project.proj");
        ensure!(
            path != master && (path.is_file() || !master.is_file()),
            "{} is a film in the older layout; convert it once with format/migrations/convert-to-compositions.py OLD_FOLDER NEW_FOLDER",
            master.display()
        );
        ensure!(
            drafts.is_none() || Project::is_index(&path),
            "index edits require a composition folder"
        );
        let disk_bytes;
        let bytes = if let Some(bytes) = drafts.and_then(|drafts| drafts.get(&path)) {
            &**bytes
        } else {
            disk_bytes =
                std::fs::read(&path).with_context(|| format!("read {}", path.display()))?;
            &disk_bytes
        };
        let base = path.parent().context("project needs a parent directory")?;
        let mut document = if Project::is_composition(&path) {
            composition::read(base, bytes, drafts, detail, &mut |path| {
                observe(path, InputOwner::Authoring)
            })?
        } else {
            ensure!(
                detail.is_none(),
                "detail edits require a composition folder"
            );
            Self {
                project: serde_json::from_slice(bytes)
                    .with_context(|| format!("parse fixture {}", path.display()))?,
                details: BTreeMap::new(),
                media: BTreeSet::new(),
                compositions: BTreeMap::new(),
                layout: crate::inspect::Layout::Single(path.clone()),
            }
        };
        document.project = document.project.resolve_inputs(base, observe)?;
        Ok(document)
    }

    /// Whether the opened index leaves a track switched on. Nothing for a
    /// project that is not a film.
    pub fn root_track_enabled(&self, track: &str) -> Option<bool> {
        match &self.layout {
            crate::inspect::Layout::Film { off, .. } => Some(!off.contains(track)),
            crate::inspect::Layout::Single(_) => None,
        }
    }

    /// The index of each composition placed in the film, as the reader opened it.
    pub(crate) fn nested_indexes(&self) -> impl Iterator<Item = &Path> {
        self.compositions.values().map(|file| file.source.as_path())
    }

    /// The file of each leaf the indexes place, as the reader opened it.
    pub(crate) fn detail_sources(&self) -> impl Iterator<Item = &Path> {
        self.details.values().map(|file| file.source.as_path())
    }

    /// The file of one leaf, by its definition key.
    pub(crate) fn detail_source(&self, key: &str) -> Option<&Path> {
        Some(self.details.get(key)?.source.as_path())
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

    /// Timed layers that a placement ends before. The placement cuts them, as a
    /// trim does. An author who wrote the artwork for a longer use may want to know.
    pub fn cut_artwork(&self) -> Result<Vec<String>> {
        fn visit(
            project: &Project,
            placements: &[crate::inspect::Placement],
            out: &mut Vec<String>,
        ) {
            for placement in placements {
                let layers = match placement.owner {
                    Some(InputOwner::Shot(index)) => project.shots[index].graphics.as_slice(),
                    Some(InputOwner::Overlay(index)) => project.overlays[index].graphics.as_slice(),
                    _ => &[],
                };
                // Inside a use that shows a window, a row plays for its film frames only.
                let length = placement.inpoint + placement.project[1] - placement.project[0];
                let mut cut = Vec::new();
                crate::graphics::cut_layers(layers, length, &mut cut);
                out.extend(cut.into_iter().map(|(layer, last)| {
                    format!(
                        "{}: {layer} is timed to frame {last} and the placement ends at frame {length}",
                        placement.path
                    )
                }));
                visit(project, &placement.children, out);
            }
        }
        let mut warnings = Vec::new();
        visit(&self.project, &self.inspection()?.placements, &mut warnings);
        Ok(warnings)
    }

    /// The CLI and the player inspect the same accepted edit without opening a render device.
    pub fn inspection(&self) -> Result<crate::inspect::Inspection> {
        use crate::inspect::{Definition, Inspection, Layout};
        let (name, placements, markers) = match &self.layout {
            Layout::Film {
                name,
                placements,
                markers,
                ..
            } => (name, placements, markers),
            Layout::Single(file) => return Inspection::single(&self.project, file),
        };
        let mut definitions = BTreeMap::new();
        for (id, file) in &self.details {
            let mut definition = match file.kind {
                Detail::Shot(index) => Definition::shot(&file.path, &self.project.shots[index]),
                Detail::Overlay => {
                    let overlay = self
                        .project
                        .overlays
                        .iter()
                        .find(|p| p.detail == *id)
                        .context("validated V2 definition has no placement")?;
                    Definition::graphics(&file.path, &overlay.graphics)
                }
                Detail::Audio | Detail::Hidden => Definition::graphics(&file.path, &[]),
            };
            definition.source = file
                .authored
                .get("source")
                .and_then(|v| v.as_str())
                .map(PathBuf::from);
            definitions.insert(id.clone(), definition);
        }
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

    /// Authored values before dependency paths or placement timing are resolved.
    pub fn detail_value(&self, id: &str) -> Result<&serde_json::Value> {
        Ok(&self
            .details
            .get(id)
            .with_context(|| format!("unplaced detail {id:?}"))?
            .authored)
    }

    pub(crate) fn detail_layer(&self, id: &str, address: &[usize]) -> Option<&serde_json::Value> {
        detailed_layer(self.detail_value(id).ok()?, address)
    }

    pub fn layer(&self, detail: &str, names: &[String]) -> Result<&Graphic> {
        let definition = self
            .details
            .get(detail)
            .with_context(|| format!("unplaced detail {detail:?}"))?;
        let mut children = match &definition.kind {
            Detail::Shot(index) => self.project.shots[*index].graphics.as_slice(),
            Detail::Overlay => self
                .project
                .overlays
                .iter()
                .find(|p| p.detail == detail)
                .context("missing graphics placement")?
                .graphics
                .as_slice(),
            Detail::Audio => anyhow::bail!("text metrics require a picture detail"),
            Detail::Hidden => anyhow::bail!("no use in this film shows {detail}"),
        };
        let mut found = None;
        for name in names {
            let mut matches = children
                .iter()
                .filter(|layer| layer.name.as_ref() == Some(name));
            let layer = matches
                .next()
                .with_context(|| format!("missing layer {name:?} in {detail}"))?;
            ensure!(
                matches.next().is_none(),
                "ambiguous sibling name {name:?} in {detail}"
            );
            children = match &layer.content {
                Content::Group { children } | Content::TransformGroup { children } => {
                    children.as_slice()
                }
                _ => &[],
            };
            found = Some(layer);
        }
        found.context("supply at least one layer name")
    }

    /// CPU preflight of dependencies for an authored edit. Shader compilation uses the render device.
    pub fn validate_assets(&self) -> Result<()> {
        crate::media::assets::PreparedAnimations::prepare(&self.project, |_| None)?.profiles(
            &self.project,
            &Default::default(),
            true,
        )?;
        crate::export::AudioSourceLengths::default().validate(&self.project.audio)?;
        crate::session::preflight_title(&self.project, None)?;
        crate::graphics::validate_document_artwork(&self.project)
    }
}

fn detailed_layer<'a>(
    detail: &'a serde_json::Value,
    address: &[usize],
) -> Option<&'a serde_json::Value> {
    let mut layers = detail.get("graphics")?;
    let (last, parents) = address.split_last()?;
    for &index in parents {
        layers = layers.get(index)?.get("content")?.get("children")?;
    }
    layers.get(*last)
}

fn detailed_layer_mut<'a>(
    detail: &'a mut serde_json::Value,
    address: &[usize],
) -> Option<&'a mut serde_json::Value> {
    let mut layers = detail.get_mut("graphics")?;
    let (last, parents) = address.split_last()?;
    for &index in parents {
        layers = layers
            .get_mut(index)?
            .get_mut("content")?
            .get_mut("children")?;
    }
    layers.get_mut(*last)
}

impl AuthoringDocument {
    /// A single frame visits the active picture placements. A committed
    /// transform visits every occurrence of each authored file.
    pub(crate) fn visit_artwork_uses<'a>(
        &'a self,
        frame: Option<u32>,
        mut visit: impl FnMut(&'a Path, InputOwner),
    ) {
        let crate::inspect::Layout::Film { placements, .. } = &self.layout else {
            return;
        };
        let mut pending = vec![placements.as_slice()];
        while let Some(placements) = pending.pop() {
            for placement in placements {
                if frame.is_some_and(|frame| {
                    !placement.enabled
                        || !(placement.project[0]..placement.project[1]).contains(&frame)
                }) {
                    continue;
                }
                if !placement.children.is_empty() {
                    pending.push(&placement.children);
                }
                if let Some(owner @ (InputOwner::Shot(_) | InputOwner::Overlay(_))) =
                    placement.owner
                    && let Some(file) = placement
                        .definition
                        .as_deref()
                        .and_then(|key| self.detail_source(key))
                {
                    visit(file, owner);
                }
            }
        }
    }

    /// The transform writer has left the index and resource references intact.
    /// Decode the changed definitions through the ordinary XML parser, then
    /// install their pose fields in all runtime occurrences.
    pub(crate) fn with_transformed_artwork(
        &self,
        draft: &Drafts,
        sites: &BTreeMap<&Path, Vec<&[usize]>>,
    ) -> Result<TransformedArtwork> {
        use transform_patch::{LayerPose, LayerTarget, TransformPatch};
        ensure!(
            matches!(self.layout, crate::inspect::Layout::Film { .. }),
            "artwork transforms require a composition"
        );
        let parsed: BTreeMap<_, _> = sites
            .iter()
            .map(|(&file, addresses)| {
                let bytes = draft
                    .get(file)
                    .context("transform artwork is missing from draft")?;
                let authored = n4_format::xml::decode(bytes)
                    .with_context(|| format!("parse detail {}", file.display()))?;
                let original = self
                    .details
                    .values()
                    .find(|detail| detail.source == file)
                    .context("transform artwork is missing from the accepted project")?;
                let mut expected = (*original.authored).clone();
                let poses = addresses
                    .iter()
                    .map(|&address| {
                        let layer = detailed_layer(&authored, address)
                            .context("transformed layer is missing from artwork")?;
                        let before = detailed_layer_mut(&mut expected, address)
                            .and_then(serde_json::Value::as_object_mut)
                            .context("transformed layer is missing from the accepted artwork")?;
                        ensure!(
                            before
                                .get("channels")
                                .and_then(|channels| channels.get("opacity"))
                                == layer["channels"].get("opacity"),
                            "a transform cannot change opacity"
                        );
                        for field in ["position", "transform", "channels"] {
                            if let Some(value) = layer.get(field) {
                                before.insert(field.into(), value.clone());
                            } else {
                                before.remove(field);
                            }
                        }
                        Ok((address, LayerPose::from_authored(layer)?))
                    })
                    .collect::<Result<Vec<_>>>()?;
                ensure!(
                    expected == authored,
                    "artwork changed outside the transformed fields in {}",
                    file.display()
                );
                Ok((file, (Arc::new(authored), poses)))
            })
            .collect::<Result<_>>()?;
        let mut next = self.clone();
        for file in next.details.values_mut() {
            if let Some((authored, _)) = parsed.get(file.source.as_path()) {
                file.authored = Arc::clone(authored);
            }
        }
        let mut targets = Vec::new();
        self.visit_artwork_uses(None, |file, owner| {
            if let Some((_, poses)) = parsed.get(file) {
                targets.extend(poses.iter().map(|(address, pose)| {
                    (
                        LayerTarget {
                            owner,
                            address: address.to_vec(),
                        },
                        pose.clone(),
                    )
                }));
            }
        });
        TransformPatch::new(targets).apply(&mut next.project)?;
        next.project.validate()?;
        Ok(TransformedArtwork(next))
    }
}

/// Exact rational frames per second, stored as [numerator, denominator] in this fixture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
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
    /// A folder opens through its composition index.
    pub(crate) fn entry_path(path: &Path) -> PathBuf {
        // One spelling for every path of a film: a row's `..` is resolved in
        // the text, so the opened index is as well.
        if path.is_dir() {
            composition::normalize(&path.join(composition::INDEX))
        } else if Self::is_composition(path) {
            composition::normalize(path)
        } else {
            path.to_owned()
        }
    }

    pub(crate) fn is_composition(path: &Path) -> bool {
        path.file_name()
            .is_some_and(|name| name == composition::INDEX)
    }

    /// A text index of placements.
    pub(crate) fn is_index(path: &Path) -> bool {
        Self::is_composition(path)
    }

    pub fn load(path: &Path) -> Result<Self> {
        Ok(AuthoringDocument::load(path, None)?.project)
    }

    pub fn duration(&self) -> Result<u32> {
        self.shots.iter().try_fold(0u32, |end, s| {
            end.checked_add(s.duration).context("timeline too long")
        })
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

    pub(crate) fn resolved(self, base: &Path) -> Result<Self> {
        self.resolve_inputs(base, &mut |_, _| {})
    }

    fn resolve_inputs(
        mut self,
        base: &Path,
        observe: &mut dyn FnMut(&Path, InputOwner),
    ) -> Result<Self> {
        let mut resolve = |path: &mut PathBuf, owner| {
            *path = base.join(&*path);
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
