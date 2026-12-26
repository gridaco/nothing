//! A prepared NCF scene: what the rest of the engine may ask of it.
mod attach;
#[cfg(feature = "host-audio")]
mod bounds;
mod brush;
#[cfg(test)]
mod cases;
mod describe;
#[cfg(feature = "host-audio")]
mod editor;
mod file;
mod filter;
mod font_inventory;
mod fonts;
mod geometry;
mod media;
mod mesh;
mod moment;
mod paint;
mod patch;
pub(crate) mod path_data;
#[cfg(feature = "host-audio")]
mod pick;
mod pixel_grid;
mod place;
mod prepare;
mod rig;
mod shader;
#[cfg(feature = "host-audio")]
mod sight;
mod space;
#[cfg(feature = "host-audio")]
mod space_pick;
mod stroke;
#[cfg(test)]
pub(crate) mod testing;
mod text;

#[cfg(feature = "host-audio")]
pub(crate) use super::text::edit::{EditLayout as NcfEditLayout, TextAffinity, TextPosition};
pub(super) use describe::Shown;
#[cfg(feature = "host-audio")]
pub(crate) use editor::{EditorPose, EditorText};
pub(crate) use font_inventory::AuthoredFonts;
#[cfg(feature = "host-audio")]
pub(crate) use geometry::EditorBoxedGeometry;
pub(crate) use patch::ArtworkPatch;
#[cfg(feature = "host-audio")]
pub(crate) use pick::PickArea;
#[cfg(feature = "host-audio")]
pub(crate) use place::POSE_ATTRIBUTES;
pub(crate) use prepare::OpeningMedia;
#[cfg(feature = "host-audio")]
pub(crate) use sight::Sight;
pub use text::measure::{TextCluster, TextMeasurement, measure_text, measure_text_for_entry};

use crate::{
    graphics::{Blend, Content, Graphic},
    media::{IndexedVideo, VideoReader},
    project::FrameRate,
    render_snapshot::RenderViewport,
};
use anyhow::{Result, ensure};
use file::SceneFile;
use nothing_format::ncf::NcfDocument;
use nothing_picture::{Bounds, Place};
use roxmltree::Node;
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    fmt,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    sync::Arc,
};

/// What describing keeps from one frame to the next. Without it every frame
/// comes out the same, only later.
#[derive(Default)]
pub(crate) struct Kept {
    footage: RefCell<VideoReader>,
    outlines: text::outlines::Outlines,
    layouts: brush::BrushLayouts,
    first_parts: describe::FirstParts,
}

impl Kept {
    /// Get ready to read the movies that the next frames show, and let go of
    /// the scenes that are gone.
    pub(super) fn begin_frame<'a>(&self, movies: impl IntoIterator<Item = &'a IndexedVideo>) {
        self.footage.borrow_mut().begin_frame(movies);
        self.first_parts.sweep();
    }

    /// How many unchanged first parts were found here since the last time.
    pub(super) fn take_part_hits(&self) -> u32 {
        self.first_parts.hits.take()
    }
}

#[derive(Clone)]
pub struct Scene {
    inputs: Arc<[String]>,
    file: Arc<SceneFile>,
    fonts: Arc<fonts::FontEnvironment>,
    media: BTreeMap<PathBuf, Arc<media::Footage>>,
}

impl fmt::Debug for Scene {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("NcfScene")
            .field(&self.file.doc.path())
            .finish()
    }
}

impl PartialEq for Scene {
    fn eq(&self, other: &Self) -> bool {
        if self.inputs != other.inputs {
            return false;
        }
        self.file == other.file && self.fonts == other.fonts
    }
}

impl Eq for Scene {}

impl Hash for Scene {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.file.hash(state);
        self.fonts.hash(state);
        self.inputs.hash(state);
    }
}

impl Scene {
    pub(crate) fn document(&self) -> &Arc<NcfDocument> {
        &self.file.doc
    }

    pub(crate) fn reference_document(&self, path: &Path) -> Option<Arc<NcfDocument>> {
        self.find_file(path).map(|file| Arc::clone(&file.doc))
    }

    pub(crate) fn reference_scene(&self, path: &Path) -> Option<Arc<Self>> {
        Some(Arc::new(Self {
            file: Arc::clone(self.find_file(path)?),
            fonts: Arc::clone(&self.fonts),
            media: self.media.clone(),
            inputs: Arc::default(),
        }))
    }

    fn find_file(&self, path: &Path) -> Option<&Arc<SceneFile>> {
        self.files().find(|file| file.doc.path() == path)
    }

    /// Its own file and those of the scenes in it, each one once.
    fn files(&self) -> impl Iterator<Item = &Arc<SceneFile>> {
        let mut pending = vec![&self.file];
        let mut visited = BTreeSet::new();
        std::iter::from_fn(move || {
            loop {
                let file = pending.pop()?;
                if visited.insert(file.doc.path()) {
                    pending.extend(file.references.values());
                    return Some(file);
                }
            }
        })
    }

    /// The files of the shaders that it links.
    pub(crate) fn shader_files(&self) -> impl Iterator<Item = &Path> {
        let programs = self.files().flat_map(|file| file.shaders.values());
        programs.map(|program| program.shader().file.as_path())
    }

    pub(crate) fn graphic(self: &Arc<Self>, fps: FrameRate) -> Graphic {
        self.wrapper(fps, false)
    }

    pub(crate) fn standalone_graphic(self: &Arc<Self>, fps: FrameRate) -> Graphic {
        self.wrapper(fps, true)
    }

    fn wrapper(self: &Arc<Self>, fps: FrameRate, standalone: bool) -> Graphic {
        Graphic {
            name: self
                .document()
                .path()
                .file_stem()
                .map(|name| name.to_string_lossy().into_owned()),
            content: Content::Ncf {
                scene: Arc::clone(self),
                fps,
                standalone,
            },
            blend: Blend::SourceOver,
            position: [0; 2],
            text_anchor: None,
            span: None,
            type_on: None,
            text_animators: Vec::new(),
            transform: None,
            motion: Vec::new(),
            channels: None,
            wipe: None,
            effects: Vec::new(),
            filter: None,
            mask: None,
            underlay: None,
        }
    }

    pub(super) fn is_still(&self) -> bool {
        self.file.still
    }

    pub(super) fn static_prefix(&self) -> usize {
        self.file.static_prefix
    }

    /// The raster's pixel density relative to the layer's authored placement.
    pub(super) fn artwork_scale(
        &self,
        viewport: RenderViewport,
        standalone: bool,
        size: [u32; 2],
    ) -> [f32; 2] {
        if !viewport.raster.fit {
            return [1.; 2];
        }
        let logical = if standalone {
            viewport.authored.map(f64::from)
        } else {
            self.file
                .viewport
                .unwrap_or(viewport.authored.map(f64::from))
        };
        std::array::from_fn(|axis| (f64::from(size[axis]) / logical[axis]) as f32)
    }

    pub(super) fn media_profiles<'a>(&'a self, profiles: &mut Vec<&'a IndexedVideo>) {
        profiles.extend(self.media.values().filter_map(|asset| asset.index()));
    }
}

type Element<'a, 'input> = Node<'a, 'input>;

fn elements<'a, 'input>(
    node: Element<'a, 'input>,
) -> impl DoubleEndedIterator<Item = Element<'a, 'input>> {
    node.children().filter(Node::is_element)
}

fn child<'a, 'input>(node: Element<'a, 'input>, name: &str) -> Option<Element<'a, 'input>> {
    elements(node).find(|n| n.has_tag_name(name))
}

fn is_drawable(node: Element<'_, '_>) -> bool {
    matches!(
        node.tag_name().name(),
        "shape" | "group" | "sequence" | "mesh" | "warp"
    )
}

fn time_dependent(node: Element<'_, '_>) -> bool {
    node.descendants()
        .any(|node| node.has_tag_name("animate") || node.has_tag_name("sequence"))
}

fn finite_scalar(value: f64) -> Result<f32> {
    let value = value as f32;
    ensure!(value.is_finite(), "nonfinite computed coordinate");
    Ok(value)
}

/// Whether all of these numbers fit into the short ones that a painter uses.
fn fit(numbers: impl IntoIterator<Item = f64>) -> bool {
    numbers.into_iter().all(|n| (n as f32).is_finite())
}

fn place_fits(place: &Place) -> bool {
    fit(place.across.into_iter().chain(place.down))
}

fn box_fits(bounds: &Bounds) -> bool {
    fit(bounds.min.into_iter().chain(bounds.max))
}

fn view_box(sides: [f64; 2]) -> Result<Bounds> {
    ensure!(fit(sides), "nonfinite computed coordinate");
    Ok(Bounds::of(sides))
}
