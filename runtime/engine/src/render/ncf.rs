//! Sample a prepared NCF scene into the native compositor's artwork texture.
mod attach;
mod backdrop;
mod brush;
#[cfg(feature = "skia-gpu")]
pub(crate) use brush::gpu::BrushBatch;

/// Reusable NCF data belongs to this painter and its active device.
/// Drop it as a unit on reset, failed recording or device replacement.
#[cfg(feature = "skia-gpu")]
#[derive(Default)]
pub(crate) struct PainterCache {
    brushes: brush::gpu::BrushCache,
    outlines: text::outlines::Outlines,
}

#[cfg(not(feature = "skia-gpu"))]
pub(crate) type BrushBatch<'a> = std::convert::Infallible;
mod filter;
mod fonts;
mod geometry;
mod media;
mod mesh;
mod paint;
mod rig;
mod rig_cpu;
mod spatial;
#[cfg(feature = "skia-gpu")]
mod spatial_gpu;
#[cfg(feature = "host-audio")]
mod spatial_pick;
mod text;

pub use text::measure::{TextCluster, TextMeasurement, measure_text, measure_text_for_entry};

use crate::render_snapshot::RenderViewport;
use crate::{
    MAX_SURFACE_DIMENSION,
    font_report::FontReportBuilder,
    graphics::{Blend, Content, Graphic, Raster, SampleTime},
    media::{IndexedVideo, VideoReader},
    project::{FrameRate, normalize},
};
use anyhow::{Context, Result, bail, ensure};
use nothing_format::{
    fonts::FontBindings,
    ncf::{self, ExactTime, FrameRate as AuthoredRate, NcfDocument, Sample, UnqualifiedAttributes},
};
use roxmltree::{Document, Node};
use skia_safe::{
    BlendMode, Canvas, ClipOp, Color, Color4f, ColorSpace, Image, M44, Matrix, Paint,
    Path as SkPath, Rect, canvas::SaveLayerRec, luma_color_filter,
};
#[cfg(feature = "host-audio")]
use skia_safe::{PathOp, Point};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    fmt,
    hash::{Hash, Hasher},
    ops::Range,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};
use yoke::{Yoke, Yokeable};

#[derive(Clone)]
pub struct Scene {
    inputs: Arc<[String]>,
    file: Arc<SceneFile>,
    fonts: Arc<fonts::FontEnvironment>,
    media: BTreeMap<PathBuf, Arc<media::Picture>>,
}

/// Inspect authored requests against one project font environment before opening its media.
pub(crate) struct AuthoredFonts {
    fonts: fonts::FontEnvironment,
}

impl AuthoredFonts {
    pub(crate) fn new(bindings: Arc<FontBindings>) -> Result<Self> {
        Ok(Self {
            fonts: fonts::FontEnvironment::new(bindings)?,
        })
    }

    pub(crate) fn collect(
        &self,
        document: Arc<NcfDocument>,
        load: &mut dyn FnMut(&Path) -> Result<Arc<NcfDocument>>,
        report: &mut FontReportBuilder,
    ) -> Result<()> {
        self.collect_file(&document, load, report, &mut BTreeSet::new())
    }

    fn collect_file(
        &self,
        document: &NcfDocument,
        load: &mut dyn FnMut(&Path) -> Result<Arc<NcfDocument>>,
        report: &mut FontReportBuilder,
        stack: &mut BTreeSet<PathBuf>,
    ) -> Result<()> {
        let key = normalize(document.path());
        if !report.visit_file(&key) {
            return Ok(());
        }
        enter_reference(stack, &key, document.path())?;
        ncf::rig::validate(document)?;
        let xml = document.xml();
        let root = xml.root_element();
        let rate = ncf::scene_rate(root)?;
        text::collect_missing_fonts(
            document,
            root,
            Sample {
                time: None,
                rate: rate.as_ref(),
            },
            &self.fonts,
            report,
        )?;
        for node in root
            .descendants()
            .filter(|node| node.has_tag_name("sequence"))
        {
            let Some(href) = node.unqualified_attribute("href") else {
                continue;
            };
            let path = reference_path(document, node, href)?;
            if is_ncf(&path) {
                ensure!(
                    !stack.contains(&path),
                    "{}: recursive NCF scene reference to {}",
                    ncf::location(document.path(), node),
                    path.display()
                );
                if report.has_visited(&path) {
                    continue;
                }
                let child = load(&path).with_context(|| ncf::location(document.path(), node))?;
                self.collect_file(&child, load, report, stack)
                    .with_context(|| ncf::location(document.path(), node))?;
            }
        }
        stack.remove(&key);
        Ok(())
    }
}

#[cfg(feature = "host-audio")]
pub(crate) use geometry::EditorBoxedGeometry;

#[cfg(feature = "host-audio")]
pub(crate) struct EditorPose {
    pub bounds: Rect,
    pub boxed: Option<EditorBoxedGeometry>,
    /// The sampled map from the layer's local coordinates to the picture.
    pub matrix: Matrix,
    /// The ordinary transform's parent, including the attachment and camera.
    pub parent: Matrix,
    pub values: [f64; 8],
}

#[cfg(feature = "host-audio")]
pub(crate) use super::text::edit::{EditLayout as NcfEditLayout, TextAffinity, TextPosition};

#[cfg(feature = "host-audio")]
pub(crate) struct EditorText {
    pub text: String,
    pub matrix: Matrix,
    pub layout: NcfEditLayout,
}

pub(crate) const POSE_ATTRIBUTES: [(&str, f64); 8] = [
    ("translate-x", 0.),
    ("translate-y", 0.),
    ("pivot-x", 0.),
    ("pivot-y", 0.),
    ("rotate", 0.),
    ("skew-x", 0.),
    ("scale-x", 1.),
    ("scale-y", 1.),
];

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

    fn copy(&self, path: &Path, byte: usize) -> Option<&str> {
        self.files.get(path)?.copies.get(&byte).map(String::as_str)
    }

    fn affects(&self, file: &SceneFile) -> bool {
        !self.files.is_empty()
            && (self.files.contains_key(file.doc.path())
                || file
                    .references
                    .values()
                    .any(|reference| self.affects(reference)))
    }

    fn at_time(&self, path: &Path, time: Option<&ExactTime>) -> Option<&FilePatch> {
        let file = self.files.get(path)?;
        (file.time.is_none() || file.time.as_ref() == time).then_some(file)
    }

    fn fields(
        &self,
        path: &Path,
        byte: usize,
        time: Option<&ExactTime>,
    ) -> Option<&[Option<f64>; POSE_ATTRIBUTES.len()]> {
        self.at_time(path, time)?.fields.get(&byte)
    }

    fn geometry(
        &self,
        path: &Path,
        byte: usize,
        time: Option<&ExactTime>,
    ) -> Option<&[Option<f64>; 2]> {
        self.at_time(path, time)?.geometry.get(&byte)
    }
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

#[derive(Yokeable)]
struct SceneTree<'a>(Document<'a>);

struct SceneFile {
    rig: Option<rig::Rig>,
    doc: Arc<NcfDocument>,
    /// The source of a prepared scene never changes, so one parse serves
    /// every frame and every pick.
    tree: Yoke<SceneTree<'static>, Arc<NcfDocument>>,
    picture_source: Vec<PictureToken>,
    viewport: Option<[f64; 2]>,
    rate: Option<AuthoredRate>,
    placements: BTreeMap<usize, ncf::Placement>,
    references: BTreeMap<String, Arc<SceneFile>>,
    images: BTreeMap<String, paint::Picture>,
    brushes: BTreeMap<String, brush::Artwork>,
    media: BTreeMap<String, Arc<media::Picture>>,
    reads_backdrop: bool,
    clip_independent: bool,
    spatial: bool,
    still: bool,
    static_prefix: usize,
}

impl SceneFile {
    fn xml(&self) -> &Document<'_> {
        &self.tree.get().0
    }
}

impl PartialEq for SceneFile {
    fn eq(&self, other: &Self) -> bool {
        self.doc.path() == other.doc.path()
            && self.picture_source == other.picture_source
            && self.references == other.references
            && self.images == other.images
            && self.brushes == other.brushes
            && self.media == other.media
    }
}

impl Eq for SceneFile {}

impl Hash for SceneFile {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.doc.path().hash(state);
        self.picture_source.hash(state);
        self.references.hash(state);
        self.images.hash(state);
        self.brushes.hash(state);
        self.media.hash(state);
    }
}

impl Scene {
    pub(crate) fn prepare(
        document: Arc<NcfDocument>,
        fonts: Arc<FontBindings>,
        load: &mut dyn FnMut(&Path) -> Result<Arc<NcfDocument>>,
        observe: &mut dyn FnMut(&Path),
    ) -> Result<Self> {
        Self::prepare_reusing(document, fonts, load, observe, None)
    }

    pub(crate) fn prepare_reusing(
        document: Arc<NcfDocument>,
        fonts: Arc<FontBindings>,
        load: &mut dyn FnMut(&Path) -> Result<Arc<NcfDocument>>,
        observe: &mut dyn FnMut(&Path),
        previous: Option<&Self>,
    ) -> Result<Self> {
        Self::prepare_with_media(document, fonts, load, observe, previous, None)
    }

    pub(crate) fn prepare_with_media(
        document: Arc<NcfDocument>,
        fonts: Arc<FontBindings>,
        load: &mut dyn FnMut(&Path) -> Result<Arc<NcfDocument>>,
        observe: &mut dyn FnMut(&Path),
        previous: Option<&Self>,
        opening: Option<&mut OpeningMedia>,
    ) -> Result<Self> {
        let mut preparation = Preparation {
            load,
            observe,
            stack: BTreeSet::new(),
            loaded: BTreeMap::new(),
            media: BTreeMap::new(),
            previous,
            opening,
        };
        let file = preparation.file(document)?;
        Ok(Self {
            file,
            fonts: Arc::new(fonts::FontEnvironment::new(fonts)?),
            media: preparation.media,
            inputs: Arc::default(),
        })
    }

    pub(crate) fn freeze_fonts(self: &Arc<Self>) -> Result<Arc<Self>> {
        if !self.fonts.has_installed_fonts() {
            return Ok(Arc::clone(self));
        }
        let mut pending = vec![self.file.as_ref()];
        let mut visited = BTreeSet::new();
        while let Some(file) = pending.pop() {
            if !visited.insert(file.doc.path()) {
                continue;
            }
            let xml = file.xml();
            for node in xml.descendants().filter(|node| node.has_tag_name("text")) {
                text::prepare_font_inputs(file.doc.path(), node, &self.fonts)?;
            }
            pending.extend(file.references.values().map(AsRef::as_ref));
        }
        Ok(Arc::new(Self {
            fonts: Arc::new(self.fonts.frozen().expect("installed font environment")),
            ..Self::clone(self)
        }))
    }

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
        let mut pending = vec![&self.file];
        let mut visited = BTreeSet::new();
        while let Some(file) = pending.pop() {
            if file.doc.path() == path {
                return Some(file);
            }
            if visited.insert(file.doc.path()) {
                pending.extend(file.references.values());
            }
        }
        None
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn references_artwork(&self, path: &Path) -> bool {
        let mut pending: Vec<_> = self.file.references.values().map(AsRef::as_ref).collect();
        let mut visited = BTreeSet::new();
        while let Some(file) = pending.pop() {
            let authored = file.doc.path();
            if authored == path {
                return true;
            }
            if visited.insert(authored) {
                pending.extend(file.references.values().map(AsRef::as_ref));
            }
        }
        false
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn retains_layer(&self, next: &Self, path: &[usize]) -> bool {
        let selectable =
            |n: Element| is_drawable(n) || n.has_tag_name("plane") || n.has_tag_name("camera");
        let before = self.document();
        let after = next.document();
        if before.path() != after.path() || path.is_empty() {
            return false;
        }
        let before_xml = before.xml();
        if before.source() == after.source() {
            return ncf::node_at(&before_xml, path).is_ok_and(selectable);
        }
        let after_xml = after.xml();
        let (mut before, mut after) = (before_xml.root_element(), after_xml.root_element());
        for &index in path {
            let (Some(old), Some(new)) = (
                elements(before).nth(index).filter(|&node| selectable(node)),
                elements(after).nth(index).filter(|&node| selectable(node)),
            ) else {
                return false;
            };
            let rig = self.file.rig.is_some() || next.file.rig.is_some();
            let authored = picture_tokens(old, rig);
            let unique = |parent| {
                elements(parent)
                    .filter(|&node| selectable(node) && picture_tokens(node, rig) == authored)
                    .take(2)
                    .count()
                    == 1
            };
            if picture_tokens(new, rig) != authored || !unique(before) || !unique(after) {
                return false;
            }
            (before, after) = (old, new);
        }
        true
    }

    /// Check the authored font cascade without constructing a picture or using a GPU.
    pub(crate) fn validate_fonts(&self) -> Result<()> {
        let mut pending = vec![self.file.as_ref()];
        let mut visited = BTreeSet::new();
        while let Some(file) = pending.pop() {
            if !visited.insert(file.doc.path()) {
                continue;
            }
            self.visit_base_text(file, text::validate_base_fonts)?;
            pending.extend(file.references.values().map(AsRef::as_ref));
        }
        Ok(())
    }

    /// Inventory authored font requests without sampling frames or constructing a picture.
    pub(crate) fn collect_missing_fonts(&self, report: &mut FontReportBuilder) -> Result<()> {
        let mut pending = vec![self.file.as_ref()];
        while let Some(file) = pending.pop() {
            if !report.visit_file(file.doc.path()) {
                continue;
            }
            let xml = file.xml();
            text::collect_missing_fonts(
                &file.doc,
                xml.root_element(),
                Sample {
                    time: None,
                    rate: file.rate.as_ref(),
                },
                &self.fonts,
                report,
            )?;
            pending.extend(file.references.values().map(AsRef::as_ref));
        }
        Ok(())
    }

    fn visit_base_text(
        &self,
        file: &SceneFile,
        mut visit: impl FnMut(&PictureContext<'_>, Element<'_, '_>) -> Result<()>,
    ) -> Result<()> {
        let xml = file.xml();
        let viewport = file.viewport.unwrap_or([1., 1.]);
        let host = attach::Host::scene(view_rect(viewport)?);
        let ctx = PictureContext {
            brushes: None,
            layers: LayerState::default(),
            file,
            fonts: &self.fonts,
            sample: Sample {
                time: None,
                rate: file.rate.as_ref(),
            },
            viewport,
            host: &host,
            reader: None,
            rig: None,
            inputs: &[],
            pose: None,
        };
        for node in xml.descendants().filter(|node| node.has_tag_name("text")) {
            visit(&ctx, node)?;
        }
        Ok(())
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

    pub(super) fn affected_by(&self, patch: &ArtworkPatch) -> bool {
        patch.affects(&self.file)
    }

    pub(super) fn static_prefix(&self) -> usize {
        self.file.static_prefix
    }

    /// At a held sample time, animation in an earlier sibling can be cached
    /// too. A patched referenced scene may be reached from an earlier sibling.
    /// The ordinary static prefix already stops before any such sequence.
    pub(super) fn held_prefix(&self, patch: &ArtworkPatch) -> usize {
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

    pub(super) fn paint_frame(
        &self,
        viewport: impl Into<RenderViewport>,
        time: SampleTime,
        fps: FrameRate,
        scale_to_output: bool,
        reader: &RefCell<VideoReader>,
        pose: Option<&ArtworkPatch>,
    ) -> Result<Raster> {
        let (size, draw) = self.frame_drawing(
            viewport.into(),
            time,
            fps,
            scale_to_output,
            reader,
            0..usize::MAX,
            pose,
        )?;
        super::path::rasterize_in(size, [0; 2], Some(ColorSpace::new_srgb()), |canvas| {
            draw(canvas, None)
        })
    }

    pub(super) fn paint_frame_on(
        &self,
        skia: &mut super::skia_gpu::SkiaGpu,
        viewport: RenderViewport,
        time: SampleTime,
        fps: FrameRate,
        scale_to_output: bool,
        reader: &RefCell<VideoReader>,
        prefix: Option<(usize, &Image)>,
        pose: Option<&ArtworkPatch>,
    ) -> Result<super::skia_gpu::Texture> {
        let start = prefix.map_or(0, |(count, _)| count);
        let (size, draw) = self.frame_drawing(
            viewport,
            time,
            fps,
            scale_to_output,
            reader,
            start..usize::MAX,
            pose,
        )?;
        skia.paint_srgb(size, [0; 2], |canvas, brushes| {
            if let Some((_, prefix)) = prefix {
                canvas.draw_image(prefix, (0., 0.), None);
            }
            draw(canvas, Some(brushes))
        })
    }

    pub(super) fn paint_prefix_on(
        &self,
        skia: &mut super::skia_gpu::SkiaGpu,
        viewport: RenderViewport,
        scale_to_output: bool,
        reader: &RefCell<VideoReader>,
        count: usize,
        held: Option<(SampleTime, FrameRate)>,
    ) -> Result<Image> {
        let (time, fps) = held.unwrap_or((SampleTime::at(0, None, 0), FrameRate(1, 1)));
        let (size, draw) =
            self.frame_drawing(viewport, time, fps, scale_to_output, reader, 0..count, None)?;
        skia.paint_image_srgb(size, |canvas, brushes| draw(canvas, Some(brushes)))
    }

    fn frame_drawing<'a>(
        &'a self,
        viewport: RenderViewport,
        time: SampleTime,
        fps: FrameRate,
        scale_to_output: bool,
        reader: &'a RefCell<VideoReader>,
        drawables: Range<usize>,
        pose: Option<&'a ArtworkPatch>,
    ) -> Result<(
        [u32; 2],
        impl FnOnce(&Canvas, Option<&BrushBatch<'_>>) -> Result<()> + 'a,
    )> {
        let time = time.exact_seconds(fps);
        let inherited = viewport.authored.map(f64::from);
        let authored = self.file.viewport.unwrap_or(inherited);
        let size = if scale_to_output {
            viewport.raster.size
        } else {
            let scale = viewport.raster.scale(viewport.authored);
            let extent = if viewport.raster.fit {
                let scaled: [f64; 2] = std::array::from_fn(|axis| authored[axis] * scale[axis]);
                // A placed scene may extend past its enclosing output. Keep
                // its complete independent raster within the device limit.
                let reduction =
                    (scaled[0].max(scaled[1]) / f64::from(MAX_SURFACE_DIMENSION)).max(1.);
                scaled.map(|side| (side / reduction).round().max(1.))
            } else {
                authored.map(f64::ceil)
            };
            ensure!(
                extent
                    .iter()
                    .all(|&n| n <= f64::from(MAX_SURFACE_DIMENSION)),
                "{}: NCF canvas exceeds native surface limits",
                self.file.doc.path().display(),
            );
            extent.map(|n| n as u32)
        };
        Ok((
            size,
            move |canvas: &Canvas, brushes: Option<&BrushBatch<'_>>| {
                if viewport.raster.fit
                    || (scale_to_output && size != authored.map(|n| n.ceil() as u32))
                {
                    let scale = std::array::from_fn::<_, 2, _>(|axis| {
                        (f64::from(size[axis]) / authored[axis]) as f32
                    });
                    ensure!(
                        scale.into_iter().all(f32::is_finite),
                        "viewport scale exceeds the native transform range"
                    );
                    canvas.scale((scale[0], scale[1]));
                }
                let picture = draw_scene(
                    canvas,
                    brushes,
                    &self.file,
                    &self.fonts,
                    &time,
                    authored,
                    reader,
                    drawables,
                    (&self.inputs, None),
                    pose,
                    LayerState::default(),
                );
                picture.and(self.fonts.check_frozen_fallbacks())
            },
        ))
    }

    pub(super) fn media_profiles<'a>(&'a self, profiles: &mut Vec<&'a IndexedVideo>) {
        profiles.extend(self.media.values().filter_map(|asset| asset.index()));
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn pick(
        &self,
        viewport: [u32; 2],
        time: &ExactTime,
        standalone: bool,
        area: PickArea,
        front_only: bool,
    ) -> Result<Vec<Vec<usize>>> {
        let output = viewport;
        let viewport = self.file.viewport.unwrap_or_else(|| output.map(f64::from));
        let mut picker = Picker {
            hits: vec![],
            path: vec![],
            front_only,
        };
        let inverse = output_scale(output, viewport, standalone)?
            .invert()
            .context("NCF output scale cannot be inverted")?;
        let area = area.mapped(&inverse)?;
        picker.scene(&self.file, &self.fonts, time, viewport, area)?;
        Ok(picker.hits)
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn editor_pose(
        &self,
        viewport: [u32; 2],
        time: &ExactTime,
        elements: &[usize],
        standalone: bool,
        pose: Option<&ArtworkPatch>,
    ) -> Result<Option<EditorPose>> {
        self.editor_scene(viewport, time, standalone, pose, |ctx, root, view| {
            let spatial = if self.file.spatial {
                let Some((&index, path)) = elements.split_first() else {
                    return Ok(None);
                };
                let Some(plane) = self::elements(root)
                    .nth(index)
                    .filter(|node| node.has_tag_name("plane"))
                else {
                    return Ok(None);
                };
                let Some(camera) = ctx.sample.perspective_camera(root, ctx.viewport)? else {
                    return Ok(None);
                };
                let Some(projection) = spatial_pick::Projection::new(
                    &camera,
                    ctx.viewport,
                    ctx.sample.plane_pose(plane)?,
                ) else {
                    return Ok(None);
                };
                Some((
                    plane,
                    path,
                    Matrix::concat(view, &projection.forward),
                    camera.clip_near..=camera.clip_far,
                ))
            } else {
                None
            };
            let host = attach::Host::plane();
            let plane_ctx = ctx.with_host(&host);
            let (ctx, root, elements, view) = spatial
                .as_ref()
                .map_or((ctx, root, elements, view), |(plane, path, matrix, _)| {
                    (&plane_ctx, *plane, *path, matrix)
                });
            selected(
                ctx,
                root,
                elements,
                view,
                |ctx, owner, world, matrix, source| {
                    let mapped = source.map(|time| ctx.mapped(time));
                    let inner = mapped.as_ref().unwrap_or(ctx);
                    let boxed = owner
                        .has_tag_name("shape")
                        .then(|| geometry::element(owner))
                        .transpose()?
                        .filter(|node| {
                            matches!(node.tag_name().name(), "rect" | "circle" | "ellipse")
                        })
                        .map(|node| geometry::boxed_geometry(inner, node))
                        .transpose()?;
                    if let Some((_, _, _, clip)) = spatial.as_ref() {
                        let Some(boxed) = boxed.as_ref() else {
                            return Ok(None);
                        };
                        let mut entries = [0.; 9];
                        matrix.get_9(&mut entries);
                        let [dx, dy, depth] = [entries[6], entries[7], entries[8]].map(f64::from);
                        if ![boxed.bounds.left, boxed.bounds.right]
                            .into_iter()
                            .all(|x| {
                                [boxed.bounds.top, boxed.bounds.bottom]
                                    .into_iter()
                                    .all(|y| {
                                        clip.contains(
                                            &(dx * f64::from(x) + dy * f64::from(y) + depth),
                                        )
                                    })
                            })
                        {
                            return Ok(None);
                        }
                    }
                    let Some(bounds) =
                        drawable_bounds(inner, owner)?.or_else(|| boxed.as_ref().map(|b| b.bounds))
                    else {
                        return Ok(None);
                    };
                    let attachment = attach::transform(ctx, owner, Matrix::new_identity())?;
                    Ok(Some(EditorPose {
                        bounds,
                        boxed,
                        matrix,
                        parent: Matrix::concat(world, &attachment),
                        values: pose_values(ctx, owner)?,
                    }))
                },
            )
        })
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn editor_text(
        &self,
        viewport: [u32; 2],
        time: &ExactTime,
        elements: &[usize],
        standalone: bool,
        replacement: Option<&str>,
    ) -> Result<Option<EditorText>> {
        if self.file.spatial {
            return Ok(None);
        }
        self.editor_scene(viewport, time, standalone, None, |ctx, root, view| {
            selected(ctx, root, elements, view, |ctx, owner, _, matrix, _| {
                if !owner.has_tag_name("shape") {
                    return Ok(None);
                }
                let geometry = geometry::element(owner)?;
                if !geometry.has_tag_name("text") {
                    return Ok(None);
                }
                Ok(
                    text::editor_layout(ctx, geometry, replacement)?.map(|(text, layout)| {
                        EditorText {
                            text,
                            matrix,
                            layout,
                        }
                    }),
                )
            })
        })
    }

    #[cfg(feature = "host-audio")]
    fn editor_scene<T>(
        &self,
        viewport: [u32; 2],
        time: &ExactTime,
        standalone: bool,
        patch: Option<&ArtworkPatch>,
        visit: impl FnOnce(&PictureContext<'_>, Element<'_, '_>, &Matrix) -> Result<T>,
    ) -> Result<T> {
        let xml = self.file.xml();
        let root = xml.root_element();
        let output = viewport;
        let viewport = self
            .file
            .viewport
            .unwrap_or_else(|| viewport.map(f64::from));
        let host = attach::Host::scene(view_rect(viewport)?);
        let ctx = PictureContext {
            brushes: None,
            layers: LayerState::default(),
            file: &self.file,
            fonts: &self.fonts,
            sample: Sample {
                time: Some(time),
                rate: self.file.rate.as_ref(),
            },
            viewport,
            host: &host,
            reader: None,
            rig: None,
            inputs: &[],
            pose: patch,
        };
        let view = Matrix::concat(
            &output_scale(output, viewport, standalone)?,
            &ctx.camera_view(root)?,
        );
        visit(&ctx, root, &view)
    }
}

/// Checks held by one opening candidate. Rendering initializes only the
/// pictures it reads, and the same pictures are validated at full acceptance.
#[derive(Default)]
pub(crate) struct OpeningMedia {
    pictures: BTreeMap<PathBuf, Arc<media::Picture>>,
    probes: media::OpeningProbes,
    checks: Vec<MediaInterval>,
}

struct MediaInterval {
    picture: Arc<media::Picture>,
    placement: ncf::Placement,
    muted: bool,
    locations: Vec<String>,
}

impl OpeningMedia {
    pub(crate) fn checkpoint(&self) -> usize {
        self.checks.len()
    }

    pub(crate) fn located_since(&mut self, checkpoint: usize, location: String) {
        for check in &mut self.checks[checkpoint..] {
            check.locations.push(location.clone());
        }
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn require_full_for_direct_movies(&self, project: &crate::Project) {
        if self.pictures.is_empty() {
            return;
        }
        let clips = project.video_clips();
        let sources = project
            .shots
            .iter()
            .filter_map(|shot| shot.source.as_deref())
            .chain(clips.iter().map(|clip| clip.source.as_path()));
        // Direct sampling depends on the completed CFR/VFR classification.
        for path in sources {
            if let Some(picture) = self.pictures.get(&canonical_path(path)) {
                picture.require_full_scan();
            }
        }
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn sampling_failed(&self) -> bool {
        self.pictures
            .values()
            .any(|picture| picture.preparation_failed())
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn release_samples(&self) {
        for picture in self.pictures.values() {
            picture.release_opening_sample();
        }
    }

    #[cfg_attr(not(feature = "host-audio"), allow(dead_code))]
    pub(crate) fn finish(self) -> Result<()> {
        for check in self.checks {
            let mut result = check.picture.validate(&check.placement, check.muted);
            for location in check.locations {
                result = result.with_context(|| location);
            }
            result?;
        }
        Ok(())
    }
}

struct Preparation<'a> {
    load: &'a mut dyn FnMut(&Path) -> Result<Arc<NcfDocument>>,
    observe: &'a mut dyn FnMut(&Path),
    stack: BTreeSet<PathBuf>,
    loaded: BTreeMap<PathBuf, Arc<SceneFile>>,
    media: BTreeMap<PathBuf, Arc<media::Picture>>,
    previous: Option<&'a Scene>,
    opening: Option<&'a mut OpeningMedia>,
}

impl Preparation<'_> {
    fn file(&mut self, doc: Arc<NcfDocument>) -> Result<Arc<SceneFile>> {
        // A scene's authored directory determines its relative references.
        // Two aliases of the same file can therefore resolve different dependencies.
        let key = normalize(doc.path());
        if let Some(file) = self.loaded.get(&key) {
            return Ok(Arc::clone(file));
        }
        enter_reference(&mut self.stack, &key, doc.path())?;
        let has_rig = ncf::rig::validate(&doc)?;
        let mut references = BTreeMap::new();
        let mut images = BTreeMap::new();
        let mut brushes = BTreeMap::new();
        let mut media = BTreeMap::new();
        let mut placements = BTreeMap::new();
        let tree: Yoke<SceneTree<'static>, _> =
            Yoke::attach_to_cart(Arc::clone(&doc), |doc| SceneTree(doc.xml()));
        let viewport;
        let rate;
        let picture_source;
        let reads_backdrop;
        let clip_independent;
        let spatial;
        let still;
        let static_prefix;
        {
            let xml = &tree.get().0;
            let root = xml.root_element();
            picture_source = picture_tokens(root, has_rig);
            viewport = ncf::viewport(root)?;
            rate = ncf::scene_rate(root)?;
            reads_backdrop = root
                .descendants()
                .any(|node| node.has_tag_name("backdrop-filter"));
            spatial = elements(root).any(|node| {
                node.has_tag_name("camera")
                    && matches!(
                        node.unqualified_attribute("projection"),
                        Some("perspective" | "orthographic")
                    )
            });
            still = !has_rig && !time_dependent(root);
            // A varying scene background or camera would change the pixels of
            // even unanimated drawables. Keep the cached prefix in output space.
            static_prefix = if has_rig
                || spatial
                || elements(root).any(|child| {
                    child.has_tag_name("animate")
                        || child.has_tag_name("camera") && time_dependent(child)
                }) {
                0
            } else {
                elements(root)
                    .filter(|&node| is_drawable(node))
                    .take_while(|&node| !time_dependent(node))
                    .count()
            };
            if has_rig {
                images = rig::textures(&doc, xml, self.observe)?;
            }
            for node in xml.descendants().filter(Node::is_element) {
                let name = node.tag_name().name();
                let placement = if name == "sequence" {
                    let rate = rate.as_ref().context("validated sequence rate")?;
                    let placement = ncf::placement(node, rate)?;
                    Some(placements.entry(node.range().start).or_insert(placement))
                } else {
                    None
                };
                if let Some(href) = brush::href(node) {
                    let path = reference_path(&doc, node, href)?;
                    (self.observe)(&path);
                    if !brushes.contains_key(href) {
                        let art = brush::Artwork::open(&path)
                            .with_context(|| ncf::location(doc.path(), node))?;
                        brushes.insert(href.to_owned(), art);
                    }
                    continue;
                }
                let Some(href) = node.unqualified_attribute("href") else {
                    continue;
                };
                if !matches!(name, "sequence" | "image") {
                    continue;
                }
                let path = reference_path(&doc, node, href)?;
                (self.observe)(&path);
                if name == "sequence" && is_ncf(&path) {
                    if !references.contains_key(href) {
                        let child =
                            (self.load)(&path).with_context(|| ncf::location(doc.path(), node))?;
                        let checkpoint = self.opening.as_deref().map(OpeningMedia::checkpoint);
                        let child = self
                            .file(child)
                            .with_context(|| ncf::location(doc.path(), node))?;
                        if let (Some(checkpoint), Some(opening)) = (checkpoint, &mut self.opening) {
                            opening.located_since(checkpoint, ncf::location(doc.path(), node));
                        }
                        references.insert(href.to_owned(), child);
                    }
                    // Two placements can use the same checked source and still
                    // have different inputs. Check each edge, even if trimmed.
                    if let Some(saved) = ncf::motion::Sample::saved_inputs(node) {
                        ncf::motion::Sample::placement_inputs(
                            references[href].xml(),
                            Some(saved),
                            &[],
                        )
                        .map_err(anyhow::Error::msg)
                        .with_context(|| ncf::location(doc.path(), node))?;
                    }
                } else if name == "image" && !images.contains_key(href) {
                    let picture = paint::Picture::open(&path)
                        .with_context(|| ncf::location(doc.path(), node))?;
                    images.insert(href.to_owned(), picture);
                } else if let Some(placement) = placement {
                    let media_key = canonical_path(&path);
                    let picture = match self.media.entry(media_key) {
                        std::collections::btree_map::Entry::Occupied(entry) => {
                            Arc::clone(entry.get())
                        }
                        std::collections::btree_map::Entry::Vacant(entry) => {
                            // Recheck the source even if the authored scene changed only
                            // in time or position. Every candidate validates its new interval.
                            let previous = self
                                .previous
                                .and_then(|scene| scene.media.get(entry.key()))
                                .filter(|picture| picture.is_current(&path));
                            let picture = if let Some(opening) = &mut self.opening {
                                Arc::clone(
                                    opening.pictures.entry(entry.key().clone()).or_insert_with(
                                        || {
                                            Arc::new(media::Picture::deferred(
                                                &path,
                                                &opening.probes,
                                            ))
                                        },
                                    ),
                                )
                            } else {
                                match previous {
                                    Some(picture) => Arc::clone(picture),
                                    None => Arc::new(
                                        media::Picture::open(&path)
                                            .with_context(|| ncf::location(doc.path(), node))?,
                                    ),
                                }
                            };
                            Arc::clone(entry.insert(picture))
                        }
                    };
                    if let Some(opening) = &mut self.opening {
                        opening.checks.push(MediaInterval {
                            picture: Arc::clone(&picture),
                            placement: placement.clone(),
                            muted: explicitly_muted(node),
                            locations: vec![ncf::location(doc.path(), node)],
                        });
                    } else {
                        picture
                            .validate(placement, explicitly_muted(node))
                            .with_context(|| ncf::location(doc.path(), node))?;
                    }
                    media.insert(href.to_owned(), picture);
                }
            }
            clip_independent = can_sample_without_pixels(root, &references);
        }
        self.stack.remove(&key);
        let file = Arc::new(SceneFile {
            rig: has_rig
                .then(|| rig::Rig::prepare(&tree.get().0))
                .transpose()?,
            doc,
            tree,
            picture_source,
            viewport,
            rate,
            placements,
            references,
            images,
            brushes,
            media,
            reads_backdrop,
            clip_independent,
            spatial,
            still,
            static_prefix,
        });
        self.loaded.insert(key, Arc::clone(&file));
        Ok(file)
    }
}

#[derive(PartialEq, Eq, Hash)]
enum PictureToken {
    Open(Box<str>, Vec<(Box<str>, Box<str>)>),
    Text(String),
    Close,
}

/// Describe picture inputs independently of the revision's editable source bytes.
/// Ordering and literal copy are observable. XML trivia and host metadata are not.
fn picture_tokens(root: Element<'_, '_>, rig: bool) -> Vec<PictureToken> {
    // A host's action label changes timing only in scenes declaring actions.
    let actions = rig
        && elements(root.document().root_element())
            .any(|n| n.tag_name().namespace().is_none() && n.has_tag_name("action"));
    let mut result = Vec::new();
    let mut pending = vec![Some(root)];
    while let Some(next) = pending.pop() {
        let Some(node) = next else {
            result.push(PictureToken::Close);
            continue;
        };
        if node.is_element() {
            let name = node.tag_name().name();
            let mut attributes: Vec<_> = node
                .attributes()
                .filter(|attr| {
                    if attr.namespace().is_some() {
                        return false;
                    }
                    if !rig && ncf::motion::rig_attribute(attr.name()) {
                        // Old documents may use these spellings as opaque metadata.
                        return false;
                    }
                    if name == "animate" && attr.name() == "action" {
                        return actions;
                    }
                    ncf::is_core_attribute(name, attr.name())
                        || name == "morph-target"
                            && node.parent_element().is_some_and(|owner| {
                                ncf::is_core_attribute(owner.tag_name().name(), attr.name())
                            })
                })
                .map(|attr| (attr.name().into(), attr.value().into()))
                .collect();
            attributes.sort_unstable();
            result.push(PictureToken::Open(name.into(), attributes));
            pending.push(None);
            pending.extend(node.children().rev().map(Some));
        } else if node.is_text()
            && node
                .parent_element()
                .is_some_and(|owner| owner.has_tag_name("text") || owner.has_tag_name("span"))
            && let Some(text) = node.text()
        {
            match result.last_mut() {
                Some(PictureToken::Text(previous)) => previous.push_str(text),
                _ => result.push(PictureToken::Text(text.to_owned())),
            }
        }
    }
    result
}

fn canonical_path(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_owned())
}

fn enter_reference(stack: &mut BTreeSet<PathBuf>, key: &Path, path: &Path) -> Result<()> {
    ensure!(
        stack.insert(key.to_owned()),
        "{}: recursive NCF scene reference",
        path.display()
    );
    ensure!(
        stack.len() <= 128,
        "{}: NCF reference nesting exceeds 128 scenes",
        path.display()
    );
    Ok(())
}

fn reference_path(document: &NcfDocument, node: Element<'_, '_>, href: &str) -> Result<PathBuf> {
    document
        .resolve_reference(href)
        // Resolve symlinks and parent components in filesystem order, like
        // the standalone preview. The image loader pins the resulting file.
        .map(|path| {
            if node.has_tag_name("image") || node.has_tag_name("mesh") {
                path
            } else {
                normalize(&path)
            }
        })
        .with_context(|| ncf::location(document.path(), node))
}

fn is_ncf(path: &Path) -> bool {
    path.extension()
        .is_some_and(|name| name.eq_ignore_ascii_case("nothing"))
}

fn explicitly_muted(node: Element<'_, '_>) -> bool {
    node.unqualified_attribute("gain")
        .is_some_and(|value| ncf::finite(value).is_ok_and(|gain| gain == 0.))
        && crate::project::ncf_audio::gain_animation(node).is_none()
}

type Element<'a, 'input> = Node<'a, 'input>;

#[derive(Clone, Copy, Default)]
struct LayerState {
    /// A zero-opacity ancestor discards the picture, but sampled errors
    /// in a rig still belong to the requested frame.
    discarded: bool,
    /// Source filters can change the device grid and layer precision.
    filtered: bool,
}

struct PictureContext<'a> {
    brushes: Option<&'a BrushBatch<'a>>,
    layers: LayerState,
    rig: Option<&'a rig::Frame>,
    inputs: &'a [String],
    file: &'a SceneFile,
    fonts: &'a fonts::FontEnvironment,
    sample: Sample<'a>,
    viewport: [f64; 2],
    host: &'a attach::Host,
    reader: Option<&'a RefCell<VideoReader>>,
    pose: Option<&'a ArtworkPatch>,
}

/// Stack entries for siblings share the enclosing clock, host and layers.
#[derive(Clone, Default)]
struct DrawableScope {
    layers: LayerState,
    time: Option<Rc<ExactTime>>,
    host: Option<Rc<attach::Host>>,
}

impl DrawableScope {
    fn context<'a>(&'a self, root: &'a PictureContext<'_>) -> PictureContext<'a> {
        PictureContext {
            layers: LayerState {
                discarded: root.layers.discarded || self.layers.discarded,
                filtered: root.layers.filtered || self.layers.filtered,
            },
            host: self.host.as_deref().unwrap_or(root.host),
            sample: Sample {
                time: self.time.as_deref().or(root.sample.time),
                rate: root.sample.rate,
            },
            ..*root
        }
    }
}

impl PictureContext<'_> {
    fn error(&self, node: Element<'_, '_>, diagnostic: impl fmt::Display) -> anyhow::Error {
        anyhow::anyhow!(
            "{}: {diagnostic}",
            ncf::location(self.file.doc.path(), node)
        )
    }

    fn points(&self, node: Element<'_, '_>) -> Result<Vec<[f64; 2]>> {
        if let Some(sample) = self.motion() {
            return Ok(sample
                .points(node)
                .map_err(|e| self.motion_error(node, e))?
                .into_iter()
                .map(|(x, y)| [x, y])
                .collect());
        }
        self.sample.points(node)
    }

    fn path_data(&self, node: Element<'_, '_>) -> Result<String> {
        if let Some(sample) = self.motion() {
            return sample
                .path_data(node)
                .map_err(|e| self.motion_error(node, e));
        }
        self.sample.path_data(node)
    }

    fn number(&self, node: Element<'_, '_>, name: &str, default: Option<f64>) -> Result<f64> {
        if let Some(sample) = self.motion() {
            return sample
                .scalar(node, name, default)
                .map_err(|e| self.motion_error(node, e));
        }
        self.sample.scalar(node, name, default)
    }

    fn scalar(&self, node: Element<'_, '_>, name: &str, default: f64) -> Result<f32> {
        let value = self.number(node, name, Some(default))?;
        finite_scalar(value)
            .with_context(|| self.error(node, format!("{name} exceeds native coordinates")))
    }

    fn copy(&self, node: Element<'_, '_>) -> Option<&str> {
        self.pose?.copy(self.file.doc.path(), node.range().start)
    }

    fn required(&self, node: Element<'_, '_>, name: &str) -> Result<f32> {
        let value = self.number(node, name, None)?;
        finite_scalar(value)
            .with_context(|| self.error(node, format!("{name} exceeds native coordinates")))
    }

    fn string(&self, node: Element<'_, '_>, name: &str, default: &str) -> Result<String> {
        if let Some(sample) = self.motion() {
            return sample
                .string(node, name, default)
                .map_err(|e| self.motion_error(node, e));
        }
        self.sample.string(node, name, default)
    }

    fn color(&self, node: Element<'_, '_>, name: &str) -> Result<Color4f> {
        let [r, g, b, a] = self.sample.colour(node, name)?;
        Ok(Color4f::new(r as f32, g as f32, b as f32, a as f32))
    }

    /// Map scene coordinates into its fixed viewport. Positive authored roll
    /// rotates the camera clockwise, so the world's view rotates the other way.
    fn camera_view(&self, scene: Element<'_, '_>) -> Result<Matrix> {
        let Some(camera) = self
            .sample
            .camera(scene, self.viewport)
            .with_context(|| self.error(scene, "sample scene camera"))?
        else {
            return Ok(Matrix::new_identity());
        };
        let [cx, cy] = camera.center;
        let [half_width, half_height] = self.viewport.map(|n| n * 0.5);
        let (sin, cos) = (-camera.roll).to_radians().sin_cos();
        let (a, b, d, e) = (
            cos * camera.zoom,
            -sin * camera.zoom,
            sin * camera.zoom,
            cos * camera.zoom,
        );
        let view = Matrix::new_all(
            a as f32,
            b as f32,
            (half_width - a * cx - b * cy) as f32,
            d as f32,
            e as f32,
            (half_height - d * cx - e * cy) as f32,
            0.,
            0.,
            1.,
        );
        ensure!(
            view.is_finite() && (camera.zoom as f32) > 0.,
            "{}",
            self.error(scene, "camera view exceeds native coordinates")
        );
        Ok(view)
    }

    fn placement_time(&self, node: Element<'_, '_>) -> Result<Option<ExactTime>> {
        let time = self
            .sample
            .time
            .context("a sequence requires a sample time")?;
        let placement = self
            .file
            .placements
            .get(&node.range().start)
            .with_context(|| self.error(node, "sequence is missing from its prepared document"))?;
        Ok(placement.source_at(time))
    }

    #[cfg(feature = "host-audio")]
    fn mapped<'a>(&'a self, time: &'a ExactTime) -> PictureContext<'a> {
        PictureContext {
            brushes: self.brushes,
            layers: self.layers,
            sample: Sample {
                time: Some(time),
                rate: self.sample.rate,
            },
            file: self.file,
            fonts: self.fonts,
            viewport: self.viewport,
            host: self.host,
            reader: self.reader,
            rig: self.rig,
            inputs: self.inputs,
            pose: self.pose,
        }
    }

    fn with_host<'a>(&'a self, host: &'a attach::Host) -> PictureContext<'a> {
        PictureContext { host, ..*self }
    }
}

fn finite_scalar(value: f64) -> Result<f32> {
    let value = value as f32;
    ensure!(value.is_finite(), "nonfinite computed coordinate");
    Ok(value)
}

fn view_rect([w, h]: [f64; 2]) -> Result<Rect> {
    Ok(Rect::from_wh(finite_scalar(w)?, finite_scalar(h)?))
}

#[cfg(feature = "host-audio")]
fn output_scale(output: [u32; 2], viewport: [f64; 2], standalone: bool) -> Result<Matrix> {
    if standalone && output != viewport.map(|n| n.ceil() as u32) {
        Ok(Matrix::scale((
            finite_scalar(f64::from(output[0]) / viewport[0])?,
            finite_scalar(f64::from(output[1]) / viewport[1])?,
        )))
    } else {
        Ok(Matrix::new_identity())
    }
}

fn draw_scene(
    canvas: &Canvas,
    brushes: Option<&BrushBatch<'_>>,
    file: &SceneFile,
    fonts: &fonts::FontEnvironment,
    time: &ExactTime,
    viewport: [f64; 2],
    reader: &RefCell<VideoReader>,
    drawables: Range<usize>,
    (inputs, saved): (&[String], Option<&str>),
    pose: Option<&ArtworkPatch>,
    layers: LayerState,
) -> Result<()> {
    let xml = file.xml();
    let frame = file
        .rig
        .as_ref()
        .map(|rig| rig.frame(xml, inputs, saved))
        .transpose()?;
    let root = xml.root_element();
    let bounds = view_rect(viewport)?;
    let host = attach::Host::scene(bounds);
    let ctx = PictureContext {
        brushes,
        layers,
        file,
        fonts,
        sample: Sample {
            time: Some(time),
            rate: file.rate.as_ref(),
        },
        viewport,
        host: &host,
        reader: Some(reader),
        rig: frame.as_ref(),
        inputs,
        pose,
    };
    let state = canvas.save();
    let result = (|| {
        canvas.clip_rect(bounds, ClipOp::Intersect, true);
        if file.spatial {
            ensure!(
                drawables == (0..usize::MAX),
                "a spatial scene needs all of its planes"
            );
            return spatial::draw(canvas, &ctx, root);
        }
        if drawables.start == 0 {
            let background = ctx.color(root, "background")?;
            if background.a > 0. {
                let mut brush = Paint::default();
                brush.set_color4f(background, None);
                canvas.draw_rect(bounds, &brush);
            }
        }
        canvas.concat(&ctx.camera_view(root)?);
        if ctx.rig.is_some() {
            ensure!(
                drawables == (0..usize::MAX),
                "rig order requires a complete paint scope"
            );
            return draw_children(canvas, &ctx, root);
        }
        for child in elements(root)
            .filter(|&node| is_drawable(node))
            .skip(drawables.start)
            .take(drawables.len())
        {
            draw_owner(canvas, &ctx, child)?;
        }
        Ok(())
    })();
    canvas.restore_to_count(state);
    result
}

fn draw_reference(
    canvas: &Canvas,
    file: &SceneFile,
    placement: Node,
    ctx: &PictureContext<'_>,
    time: &ExactTime,
    reader: &RefCell<VideoReader>,
) -> Result<()> {
    let viewport = file.viewport.unwrap_or(ctx.viewport);
    let draw = |canvas| {
        draw_scene(
            canvas,
            ctx.brushes,
            file,
            ctx.fonts,
            time,
            viewport,
            reader,
            0..usize::MAX,
            (ctx.inputs, ncf::motion::Sample::saved_inputs(placement)),
            ctx.pose,
            ctx.layers,
        )
    };
    // The spatial branch already produces one isolated viewport picture.
    if file.spatial || !file.reads_backdrop {
        return draw(canvas);
    }

    // Evaluate a backdrop-reading scene inside its own viewport. A parent's
    // clip or the bounding box of a rotated placement is not its sampling edge.
    let bounds = view_rect(viewport)?;
    let transform = canvas.local_to_device_as_3x3();
    let scale = [(1., 0.), (0., 1.)].map(|axis| transform.map_vector(axis).length());
    let size = std::array::from_fn::<_, 2, _>(|axis| {
        (viewport[axis] * f64::from(scale[axis]))
            .ceil()
            .clamp(1., f64::from(MAX_SURFACE_DIMENSION)) as i32
    });
    let info = skia_safe::ImageInfo::new(
        (size[0], size[1]),
        skia_safe::ColorType::RGBA8888,
        skia_safe::AlphaType::Premul,
        ColorSpace::new_srgb(),
    );
    let mut surface = canvas
        .new_surface(&info, None)
        .context("allocate referenced backdrop scope")?;
    let target = surface.canvas();
    target.clear(Color::TRANSPARENT);
    target.scale((
        size[0] as f32 / bounds.width(),
        size[1] as f32 / bounds.height(),
    ));
    draw(target)?;
    let mut brush = Paint::default();
    brush.set_anti_alias(true);
    canvas.draw_image_rect_with_sampling_options(
        surface.image_snapshot(),
        None,
        bounds,
        skia_safe::FilterMode::Linear,
        &brush,
    );
    Ok(())
}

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

#[cfg(test)]
thread_local! {
    static EMPTY_GROUP_CLIPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

// A zero-opacity group still samples every descendant. Keep its device
// clip if a mask, effect, mesh, or scatter budget can observe it. Follow
// references prepared for this revision and leave media on its usual path.
fn can_sample_without_pixels(
    root: Element<'_, '_>,
    references: &BTreeMap<String, Arc<SceneFile>>,
) -> bool {
    root.descendants()
        .filter(Node::is_element)
        .all(|node| match node.tag_name().name() {
            "mask" | "clip" | "filter" | "backdrop-filter" | "box-shadow" | "plane" | "mesh"
            | "warp" | "image" | "text" => false,
            // Only a fixed stretch. An animated brush can require a different
            // device-dependent work check at the current sample.
            "brush" => {
                matches!(
                    node.unqualified_attribute("type"),
                    Some("stretch" | "stretch-progressive")
                ) && elements(node).next().is_none()
            }
            "sequence" => node.unqualified_attribute("href").is_none_or(|href| {
                references
                    .get(href)
                    .is_some_and(|file| file.clip_independent)
            }),
            _ => true,
        })
}

fn time_dependent(node: Element<'_, '_>) -> bool {
    node.descendants()
        .any(|node| node.has_tag_name("animate") || node.has_tag_name("sequence"))
}

fn draw_children(canvas: &Canvas, ctx: &PictureContext<'_>, node: Element<'_, '_>) -> Result<()> {
    if ctx.rig.is_some() {
        let mut pending = Vec::new();
        rig::schedule(ctx, node, &DrawableScope::default(), &mut pending)?;
        return draw_steps(canvas, ctx, pending);
    }
    for element in elements(node).filter(|&n| is_drawable(n)) {
        draw_owner(canvas, ctx, element)?;
    }
    Ok(())
}

fn pose_values(ctx: &PictureContext<'_>, node: Element<'_, '_>) -> Result<[f64; 8]> {
    let mut values = [0.; 8];
    let fields = ctx
        .pose
        .and_then(|pose| pose.fields(ctx.file.doc.path(), node.range().start, ctx.sample.time));
    for (index, (value, (name, default))) in values.iter_mut().zip(POSE_ATTRIBUTES).enumerate() {
        *value = if let Some(held) = fields.and_then(|fields| fields[index]) {
            held
        } else {
            ctx.number(node, name, Some(default))?
        };
        finite_scalar(*value)
            .with_context(|| ctx.error(node, format!("{name} exceeds native coordinates")))?;
    }
    Ok(values)
}

fn transform(ctx: &PictureContext<'_>, node: Element<'_, '_>) -> Result<Option<Matrix>> {
    if ctx.rig.is_some() && ncf::motion::painted::in_warp(node) {
        // Groups below a warp are baked into the mesh before the lattice bends it.
        return Ok(Some(Matrix::new_identity()));
    }
    let [tx, ty, px, py, rotate, skew, sx, sy] = pose_values(ctx, node)?.map(|v| v as f32);
    // Collapsed rig groups can contain a chain that refuses this sample.
    // Let Skia collapse their geometry after evaluating those descendants.
    if (sx == 0. || sy == 0.) && ctx.rig.is_none() {
        return Ok(None);
    }
    ensure!(
        (-90. ..90.).contains(&skew) && skew != -90.,
        "{}",
        ctx.error(node, "skew-x must be between -90 and 90 degrees")
    );
    let k = skew.to_radians().tan();
    let (s, c) = rotate.to_radians().sin_cos();
    let (a, b, d, e) = (c * sx, (c * k - s) * sy, s * sx, (s * k + c) * sy);
    let matrix = Matrix::new_all(
        a,
        b,
        tx + px - a * px - b * py,
        d,
        e,
        ty + py - d * px - e * py,
        0.,
        0.,
        1.,
    );
    ensure!(
        matrix.is_finite(),
        "{}",
        ctx.error(node, "transform exceeds native coordinates")
    );
    attach::transform(ctx, node, matrix).map(Some)
}

struct SampledOwner<'a, 'input> {
    node: Element<'a, 'input>,
    state: usize,
    sample: Option<ExactTime>,
    geometry: Option<(Element<'a, 'input>, geometry::Geometry<'a, 'input>)>,
    blend: BlendMode,
    pass_through: bool,
    opacity: f32,
    sigma: Option<f32>,
}

enum Draw<'a, 'input> {
    Member(Element<'a, 'input>, Element<'a, 'input>),
    Resume(SampledOwner<'a, 'input>),
    Owner(Element<'a, 'input>),
    Shape(
        Element<'a, 'input>,
        Element<'a, 'input>,
        geometry::Geometry<'a, 'input>,
    ),
    Restore(usize),
    Finish {
        state: usize,
        filter: Option<usize>,
        clip: Option<Element<'a, 'input>>,
        mask: Option<Element<'a, 'input>>,
    },
}

fn draw_owner(canvas: &Canvas, root: &PictureContext<'_>, node: Element<'_, '_>) -> Result<()> {
    draw_steps(
        canvas,
        root,
        vec![(Draw::Owner(node), DrawableScope::default())],
    )
}

fn draw_steps<'a, 'input>(
    canvas: &Canvas,
    root: &PictureContext<'_>,
    mut pending: Vec<(Draw<'a, 'input>, DrawableScope)>,
) -> Result<()> {
    // Finish each owner's filter and mask only after its children have painted.
    let destination = canvas;
    let initial = destination.save_count();
    let mut masks = Vec::<backdrop::MaskSurface>::new();
    while let Some((step, scope)) = pending.pop() {
        let ctx = &scope.context(root);
        let painted = if matches!(step, Draw::Resume(_)) {
            Some(masks.pop().expect("pending backdrop mask"))
        } else {
            None
        };
        let canvas = masks
            .last_mut()
            .map_or(destination, backdrop::MaskSurface::canvas);
        let result = match step {
            Draw::Member(member, parent) => {
                rig::enter(canvas, ctx, member, parent, &scope, &mut pending)
            }
            Draw::Owner(owner) => begin_owner(canvas, ctx, owner, &scope, &mut pending)
                .map(|surface| masks.extend(surface))
                .with_context(|| ncf::location(root.file.doc.path(), owner)),
            Draw::Resume(owner) => {
                let node = owner.node;
                paint_owner(canvas, ctx, owner, scope.clone(), painted, &mut pending)
                    .with_context(|| ncf::location(root.file.doc.path(), node))
            }
            Draw::Shape(shape, element, geometry) => {
                draw_shape(canvas, ctx, shape, element, &geometry)
                    .with_context(|| ncf::location(root.file.doc.path(), shape))
            }
            Draw::Restore(state) => {
                canvas.restore_to_count(state);
                Ok(())
            }
            Draw::Finish {
                state,
                filter,
                clip,
                mask,
            } => {
                if let Some(filter) = filter {
                    canvas.restore_to_count(filter);
                }
                if let Some(clip) = clip
                    && let Err(error) = rig::apply_clip(canvas, ctx, clip)
                {
                    destination.restore_to_count(initial);
                    return Err(error);
                }
                if let Some(mask) = mask {
                    begin_mask_layer(canvas, ctx, mask, BlendMode::DstIn, None)
                        .with_context(|| ncf::location(root.file.doc.path(), mask))
                        .map(|source| {
                            if let Some(source) = source {
                                // An alpha or luminance source can itself own a mask.
                                pending.push((Draw::Restore(state), DrawableScope::default()));
                                pending.push((Draw::Owner(source), scope));
                            } else {
                                canvas.restore_to_count(state);
                            }
                        })
                } else {
                    canvas.restore_to_count(state);
                    Ok(())
                }
            }
        };
        if let Err(error) = result {
            destination.restore_to_count(initial);
            return Err(error);
        }
    }
    Ok(())
}

fn begin_owner<'a, 'input>(
    canvas: &Canvas,
    ctx: &PictureContext<'_>,
    node: Element<'a, 'input>,
    scope: &DrawableScope,
    pending: &mut Vec<(Draw<'a, 'input>, DrawableScope)>,
) -> Result<Option<backdrop::MaskSurface>> {
    let name = node.tag_name().name();
    if name == "mesh" {
        rig::paint_mesh(canvas, ctx, node, false)?;
        return Ok(None);
    }
    let sample = if name == "sequence" {
        let Some(source) = ctx.placement_time(node)? else {
            return Ok(None);
        };
        Some(source)
    } else {
        None
    };
    let Some(matrix) = transform(ctx, node)? else {
        return Ok(None);
    };
    let opacity = ctx.scalar(node, "opacity", 1.)?;
    ensure!(
        (0. ..=1.).contains(&opacity),
        "{}",
        ctx.error(node, "opacity must be in [0, 1]")
    );
    // A hidden rig can still reach an open bound on this sample. Evaluate
    // the subtree and let the ordinary compositing step discard its pixels.
    if opacity == 0. && ctx.rig.is_none() {
        return Ok(None);
    }
    let opacity = if name == "group"
        && let Some(sample) = ctx.motion()
    {
        opacity
            * finite_scalar(
                sample
                    .pose_opacity(node)
                    .map_err(|e| ctx.motion_error(node, e))?,
            )?
    } else {
        opacity
    };
    let state = canvas.save();
    canvas.concat(&matrix);
    let mask = child(node, "mask");
    let geometry = if name == "shape" {
        let node = geometry::element(node)?;
        Some((
            node,
            geometry::resolve(ctx, node, true)
                .with_context(|| ncf::location(ctx.file.doc.path(), node))?,
        ))
    } else {
        None
    };
    let host = geometry
        .as_ref()
        .map(|(_, g)| Rc::new(attach::Host::shape(g)));
    let local_ctx = host.as_ref().map(|host| ctx.with_host(host));
    let ctx = local_ctx.as_ref().unwrap_or(ctx);
    let source_filter = child(node, "filter");
    let default = if name == "group" {
        "pass-through"
    } else {
        "normal"
    };
    let (blend, pass_through) = match ctx.string(node, "blend-mode", default)?.as_str() {
        "normal" => (BlendMode::SrcOver, false),
        "multiply" => (BlendMode::Multiply, false),
        "screen" => (BlendMode::Screen, false),
        "pass-through" => (
            BlendMode::SrcOver,
            !source_filter.is_some_and(|filter| elements(filter).next().is_some()),
        ),
        mode => bail!(
            "{}",
            ctx.error(node, format!("unsupported drawable blend mode {mode}"))
        ),
    };
    let backdrop_filter = child(node, "backdrop-filter");
    // Collapsed rig branches still sample their descendants, but a backdrop
    // mask needs a device extent and an inverse transform. Use an ordinary
    // isolated mask when there is no visible backdrop to replace.
    let collapsed_mask = ctx.rig.is_some()
        && (mask.is_some() || child(node, "clip").is_some())
        && (pass_through || backdrop_filter.is_some())
        && (canvas.is_clip_empty() || canvas.local_to_device_as_3x3().invert().is_none());
    let pass_through = pass_through && !collapsed_mask;
    if blend == BlendMode::SrcOver
        && opacity == 1.
        && mask.is_none()
        && source_filter.is_none()
        && backdrop_filter.is_none()
        && let Some((element, geometry)) = &geometry
        && !element.has_tag_name("text")
        && let Some(stack) = child(node, "fill").or_else(|| child(node, "stroke"))
        && elements(node)
            .all(|item| item == *element || item == stack || item.has_tag_name("animate"))
    {
        let mut paints = elements(stack).filter(|paint| paint.has_tag_name("paint"));
        if let Some(paint) = paints.next()
            && paints.next().is_none()
            && ctx.string(paint, "blend-mode", "normal")? == "normal"
        {
            // A single source-over draw needs no isolated layer.
            if stack.has_tag_name("stroke") {
                draw_stroke(canvas, ctx, stack, geometry)
            } else {
                paint::stack(canvas, ctx, stack, &geometry.path, geometry.paint_bounds)
            }?;
            canvas.restore_to_count(state);
            return Ok(None);
        }
    }
    let sigma = backdrop_filter
        .map(|filter| {
            backdrop::active_sigma(canvas, ctx, filter, geometry.as_ref().map(|(_, g)| &g.path))
        })
        .transpose()?
        .flatten()
        .filter(|_| !collapsed_mask);
    let mut inner = scope.clone();
    inner.layers.discarded |= opacity == 0.;
    if let Some(host) = &host {
        inner.host = Some(Rc::clone(host));
    }
    let owner = SampledOwner {
        node,
        state,
        sample,
        geometry,
        blend,
        pass_through,
        opacity,
        sigma,
    };
    if (sigma.is_some() || pass_through)
        && let Some(mask) = mask
        && ctx.string(mask, "type", "")? != "geometry"
    {
        // A backdrop needs the painted coverage before drawing its source.
        // Resume on the enclosing canvas once the mask's own layers finish.
        let mut surface = backdrop::MaskSurface::new(canvas, None)?;
        let source = begin_mask_layer(surface.canvas(), ctx, mask, BlendMode::Src, None)?
            .context("expected a painted mask")?;
        pending.push((Draw::Resume(owner), inner.clone()));
        pending.push((Draw::Owner(source), inner));
        return Ok(Some(surface));
    }
    paint_owner(canvas, ctx, owner, inner, None, pending)?;
    Ok(None)
}

fn paint_owner<'a, 'input>(
    canvas: &Canvas,
    ctx: &PictureContext<'_>,
    owner: SampledOwner<'a, 'input>,
    mut inner: DrawableScope,
    painted: Option<backdrop::MaskSurface>,
    pending: &mut Vec<(Draw<'a, 'input>, DrawableScope)>,
) -> Result<()> {
    let SampledOwner {
        node,
        state,
        sample,
        geometry,
        blend,
        pass_through,
        opacity,
        sigma,
    } = owner;
    let mask = child(node, "mask");
    let source_filter = child(node, "filter");
    let clip = child(node, "clip");
    let has_backdrop = sigma.is_some();
    if let Some(sigma) = sigma {
        backdrop::begin(
            canvas,
            ctx,
            sigma,
            geometry.as_ref().map(|(_, g)| &g.path),
            node,
            opacity,
            painted,
        )?;
    } else if let Some(painted) = painted {
        painted.apply(canvas, ctx, clip, opacity)?;
    } else if pass_through {
        backdrop::begin_group_replacement(canvas, ctx, node, mask, opacity)?;
        // Preserve the replacement layer's own clip, transform and restore.
        // Only work inside it is invisible.
        if opacity == 0.
            && node.has_tag_name("group")
            && !ctx.layers.discarded
            && !ctx.layers.filtered
            && (ctx.file.clip_independent || can_sample_without_pixels(node, &ctx.file.references))
        {
            canvas.clip_rect(Rect::default(), ClipOp::Intersect, false);
            #[cfg(test)]
            EMPTY_GROUP_CLIPS.set(EMPTY_GROUP_CLIPS.get() + 1);
        }
    }
    if !pass_through {
        let source_opacity = if has_backdrop { 1. } else { opacity };
        if blend == BlendMode::SrcOver {
            canvas.save_layer_alpha_f(None, source_opacity);
        } else {
            let mut composite = Paint::default();
            composite.set_blend_mode(blend).set_alpha_f(source_opacity);
            canvas.save_layer(&SaveLayerRec::default().paint(&composite));
        }
    }
    let filter = source_filter
        .map(|filter| filter::begin(canvas, ctx, filter))
        .transpose()?
        .flatten();
    inner.layers.filtered |= filter.is_some();
    pending.push((
        Draw::Finish {
            state,
            filter,
            // Backdrop and pass-through replacements apply both coverages
            // once on restore, including for an isolated source over a blur.
            clip: clip.filter(|_| !has_backdrop && !pass_through),
            mask: mask.filter(|_| !has_backdrop && !pass_through),
        },
        inner.clone(),
    ));
    if let Some((element, geometry)) = geometry {
        // Attachment order is defined by the geometry's position in the XML.
        let mut children = elements(node).rev();
        for child in children
            .by_ref()
            .take_while(|&n| n != element)
            .filter(|&n| is_drawable(n))
        {
            pending.push((Draw::Owner(child), inner.clone()));
        }
        pending.push((Draw::Shape(node, element, geometry), inner.clone()));
        pending.extend(
            children
                .filter(|&n| is_drawable(n))
                .map(|child| (Draw::Owner(child), inner.clone())),
        );
        return Ok(());
    }
    if let Some(source) = sample {
        if let Some(href) = node.unqualified_attribute("href") {
            let source = &source;
            let reader = ctx.reader.expect("picture-sampling decoder");
            if let Some(file) = ctx.file.references.get(href) {
                draw_reference(canvas, file, node, &inner.context(ctx), source, reader)?;
            } else {
                let picture = ctx
                    .file
                    .media
                    .get(href)
                    .with_context(|| ctx.error(node, "missing prepared sequence source"))?;
                picture.draw(canvas, &mut reader.borrow_mut(), source)?;
            }
            return Ok(());
        }
        inner.time = Some(Rc::new(source));
    }
    if ctx.rig.is_some() {
        return rig::schedule(ctx, node, &inner, pending);
    }
    pending.extend(
        elements(node)
            .rev()
            .filter(|&n| is_drawable(n))
            .map(|child| (Draw::Owner(child), inner.clone())),
    );
    Ok(())
}

fn draw_shape(
    canvas: &Canvas,
    ctx: &PictureContext<'_>,
    shape: Element<'_, '_>,
    node: Element<'_, '_>,
    geometry: &geometry::Geometry<'_, '_>,
) -> Result<()> {
    filter::box_shadows(canvas, ctx, shape, node, &geometry.path, false)?;
    for (coverage, fill) in &geometry.fills {
        paint::stack(canvas, ctx, *fill, coverage, geometry.paint_bounds)?;
    }
    if let Some(fill) = child(shape, "fill").filter(|_| !node.has_tag_name("text")) {
        paint::stack(canvas, ctx, fill, &geometry.path, geometry.paint_bounds)?;
    }
    filter::box_shadows(canvas, ctx, shape, node, &geometry.path, true)?;
    for stroke in elements(shape).filter(|n| n.has_tag_name("stroke")) {
        draw_stroke(canvas, ctx, stroke, geometry)?;
    }
    Ok(())
}

fn draw_stroke(
    canvas: &Canvas,
    ctx: &PictureContext<'_>,
    stroke: Element<'_, '_>,
    geometry: &geometry::Geometry<'_, '_>,
) -> Result<()> {
    // Even a single magnified axis can expose facets. Keep the fit
    // isotropic so a shear or a stretch never changes arc-length ratios.
    let matrix = canvas.local_to_device_as_3x3();
    let scale = matrix.max_scale();
    let pixel = if scale.is_finite() && scale > 0. {
        1. / scale
    } else {
        1.
    };
    let mark = geometry::stroke_mark(ctx, stroke, geometry, Some(pixel))
        .with_context(|| ncf::location(ctx.file.doc.path(), stroke))?;
    match &mark {
        geometry::Mark::Path(coverage) => {
            paint::stack(canvas, ctx, stroke, coverage, geometry.paint_bounds)
        }
        geometry::Mark::Tone(mark) => {
            paint::stack_toned(canvas, ctx, stroke, mark, geometry.paint_bounds)
        }
    }
}

#[cfg(feature = "host-audio")]
fn draw_mask(canvas: &Canvas, ctx: &PictureContext<'_>, mask: Element<'_, '_>) -> Result<()> {
    let state = canvas.save_count();
    let result = begin_mask_layer(canvas, ctx, mask, BlendMode::DstIn, None)
        .and_then(|source| source.map_or(Ok(()), |source| draw_owner(canvas, ctx, source)));
    canvas.restore_to_count(state);
    result
}

/// Open a coverage layer and return any painted source still to draw into it.
/// The caller restores the layer after the source has finished.
fn begin_mask_layer<'a, 'input>(
    canvas: &Canvas,
    ctx: &PictureContext<'_>,
    mask: Element<'a, 'input>,
    blend: BlendMode,
    geometry: Option<&SkPath>,
) -> Result<Option<Element<'a, 'input>>> {
    let source = child(mask, "shape")
        .or_else(|| child(mask, "mesh"))
        .with_context(|| ctx.error(mask, "mask needs one source"))?;
    let kind = ctx.string(mask, "type", "")?;
    let mut brush = Paint::default();
    brush.set_blend_mode(blend);
    if kind == "luminance" {
        brush.set_color_filter(luma_color_filter::new());
    }
    canvas.save_layer(&SaveLayerRec::default().paint(&brush));
    match kind.as_str() {
        "geometry" if source.has_tag_name("mesh") => {
            rig::paint_mesh(canvas, ctx, source, true)?;
            Ok(None)
        }
        "geometry" => {
            let sampled;
            let path = match geometry {
                Some(path) => path,
                None => {
                    sampled = geometry_path(ctx, source)?;
                    &sampled
                }
            };
            let mut coverage = Paint::default();
            coverage.set_color(Color::WHITE).set_anti_alias(true);
            canvas.draw_path(path, &coverage);
            Ok(None)
        }
        "luminance" | "alpha" => Ok(Some(source)),
        _ => bail!("{}", ctx.error(mask, "unknown mask type")),
    }
}

fn geometry_path(ctx: &PictureContext<'_>, shape: Element<'_, '_>) -> Result<SkPath> {
    let Some(matrix) = transform(ctx, shape)? else {
        return Ok(SkPath::new());
    };
    let geometry = geometry::resolve(ctx, geometry::element(shape)?, false)?;
    ensure!(
        !geometry.is_open,
        "{}",
        ctx.error(shape, "a geometry mask requires a closed region")
    );
    geometry
        .path
        .try_make_transform(&matrix)
        .with_context(|| ctx.error(shape, "transformed geometry exceeds native coordinates"))
}

#[cfg(feature = "host-audio")]
#[derive(Clone)]
pub(crate) enum PickArea {
    Point(Point),
    Region(SkPath),
}

#[cfg(feature = "host-audio")]
impl PickArea {
    fn mapped(self, matrix: &Matrix) -> Result<Self> {
        Ok(match self {
            Self::Point(point) => Self::Point(matrix.map_point(point)),
            Self::Region(region) => Self::Region(
                region
                    .try_make_transform(matrix)
                    .context("pick region exceeds native coordinates")?,
            ),
        })
    }

    fn clipped(&self, clip: &SkPath) -> Option<Self> {
        match self {
            Self::Point(point) => clip.contains(*point).then_some(Self::Point(*point)),
            Self::Region(region) => region
                .op(clip, PathOp::Intersect)
                .filter(|intersection| !intersection.is_empty())
                .map(Self::Region),
        }
    }
}

#[cfg(feature = "host-audio")]
struct Picker {
    hits: Vec<Vec<usize>>,
    path: Vec<usize>,
    front_only: bool,
}

#[cfg(feature = "host-audio")]
enum Pick<'a, 'input> {
    Owner(usize),
    Geometry(Element<'a, 'input>, geometry::Geometry<'a, 'input>),
    Backdrop(Element<'a, 'input>, SkPath),
}

#[cfg(feature = "host-audio")]
struct PickStep<'a, 'input> {
    action: Pick<'a, 'input>,
    node: Element<'a, 'input>,
    depth: usize,
    area: PickArea,
    scope: DrawableScope,
}

#[cfg(feature = "host-audio")]
impl Picker {
    fn finished(&self) -> bool {
        self.front_only && !self.hits.is_empty()
    }

    /// Return whether the scene background covers the query, independently of
    /// its drawable hits. A referenced scene can be picked as one occurrence.
    fn scene(
        &mut self,
        file: &SceneFile,
        fonts: &fonts::FontEnvironment,
        time: &ExactTime,
        viewport: [f64; 2],
        area: PickArea,
    ) -> Result<bool> {
        let bounds = view_rect(viewport)?;
        let Some(area) = area.clipped(&SkPath::rect(bounds, None)) else {
            return Ok(false);
        };
        let host = attach::Host::scene(bounds);
        let ctx = PictureContext {
            brushes: None,
            layers: LayerState::default(),
            file,
            fonts,
            viewport,
            host: &host,
            reader: None,
            rig: None,
            inputs: &[],
            pose: None,
            sample: Sample {
                time: Some(time),
                rate: file.rate.as_ref(),
            },
        };
        let xml = file.xml();
        let root = xml.root_element();
        if file.spatial {
            spatial_pick::pick(self, &ctx, root, &area)?;
            return Ok(ctx.color(root, "background")?.a > 0.);
        }
        let inverse = ctx
            .camera_view(root)?
            .invert()
            .context("camera view cannot be inverted")?;
        self.children(&ctx, root, &area.mapped(&inverse)?, |_| true)?;
        Ok(ctx.color(root, "background")?.a > 0.)
    }

    fn children(
        &mut self,
        ctx: &PictureContext<'_>,
        parent: Element<'_, '_>,
        area: &PickArea,
        include: impl Fn(Element<'_, '_>) -> bool,
    ) -> Result<()> {
        let start = self.path.len();
        let mut pending = elements(parent)
            .enumerate()
            .filter(|&(_, n)| is_drawable(n) && include(n))
            .map(|(index, node)| PickStep {
                action: Pick::Owner(index),
                node,
                depth: start,
                area: area.clone(),
                scope: DrawableScope::default(),
            })
            .collect::<Vec<_>>();
        while let Some(step) = pending.pop() {
            self.path.truncate(step.depth);
            self.visit(ctx, step, &mut pending)?;
            if self.finished() {
                break;
            }
        }
        self.path.truncate(start);
        Ok(())
    }

    fn visit<'a, 'input>(
        &mut self,
        root: &PictureContext<'_>,
        step: PickStep<'a, 'input>,
        pending: &mut Vec<PickStep<'a, 'input>>,
    ) -> Result<()> {
        let PickStep {
            action,
            node,
            area,
            mut scope,
            ..
        } = step;
        let ctx = &scope.context(root);
        match action {
            Pick::Owner(index) => self.path.push(index),
            Pick::Backdrop(adjustment, path) => {
                if backdrop::sigma(ctx, adjustment)? > 0. && area.clipped(&path).is_some() {
                    self.hits.push(self.path.clone());
                }
                return Ok(());
            }
            Pick::Geometry(element, geometry) => {
                let mut covered = if element.has_tag_name("text") {
                    geometry
                        .fills
                        .iter()
                        .any(|(path, _)| area.clipped(path).is_some())
                } else {
                    child(node, "fill").is_some() && area.clipped(&geometry.path).is_some()
                };
                for stroke in elements(node).filter(|n| n.has_tag_name("stroke")) {
                    if covered {
                        break;
                    }
                    covered = area
                        .clipped(&geometry::stroke(ctx, stroke, &geometry)?)
                        .is_some();
                }
                if covered {
                    self.hits.push(self.path.clone());
                } else if let Some(adjustment) = child(node, "backdrop-filter") {
                    // The backdrop lies behind even the attachments below the geometry.
                    pending.push(PickStep {
                        action: Pick::Backdrop(adjustment, geometry.path),
                        node,
                        depth: self.path.len(),
                        area: area.clone(),
                        scope: scope.clone(),
                    });
                }
                for (index, child) in elements(node)
                    .take_while(|&n| n != element)
                    .enumerate()
                    .filter(|&(_, n)| is_drawable(n))
                {
                    pending.push(PickStep {
                        action: Pick::Owner(index),
                        node: child,
                        depth: self.path.len(),
                        area: area.clone(),
                        scope: scope.clone(),
                    });
                }
                return Ok(());
            }
        }
        let source = if node.has_tag_name("sequence") {
            let Some(source) = ctx.placement_time(node)? else {
                return Ok(());
            };
            Some(source)
        } else {
            None
        };
        let Some(inverse) = transform(ctx, node)?.and_then(|m| m.invert()) else {
            return Ok(());
        };
        if ctx.scalar(node, "opacity", 1.)? == 0. {
            return Ok(());
        }
        let mut area = area.mapped(&inverse)?;
        let shape = node
            .has_tag_name("shape")
            .then(|| {
                let element = geometry::element(node)?;
                Ok::<_, anyhow::Error>((element, geometry::resolve(ctx, element, true)?))
            })
            .transpose()?;
        if let Some((_, geometry)) = &shape {
            scope.host = Some(Rc::new(attach::Host::shape(geometry)));
        }
        let ctx = &scope.context(root);
        if let Some(mask) = child(node, "mask") {
            match &area {
                PickArea::Point(point) if !mask_covers(ctx, mask, *point)? => return Ok(()),
                PickArea::Point(_) => {}
                PickArea::Region(_) => {
                    if ctx.string(mask, "type", "")? != "geometry" {
                        return Ok(());
                    }
                    let source = child(mask, "shape").context("geometry mask needs a shape")?;
                    let Some(clipped) = area.clipped(&geometry_path(ctx, source)?) else {
                        return Ok(());
                    };
                    area = clipped;
                }
            }
        }
        if let Some(source) = source {
            if let Some(href) = node.unqualified_attribute("href") {
                let covered = if let Some(file) = ctx.file.references.get(href) {
                    let mut referenced = Picker {
                        hits: vec![],
                        path: vec![],
                        front_only: true,
                    };
                    let viewport = file.viewport.unwrap_or(ctx.viewport);
                    let background = referenced.scene(file, ctx.fonts, &source, viewport, area)?;
                    background || !referenced.hits.is_empty()
                } else if let Some(index) =
                    ctx.file.media.get(href).and_then(|picture| picture.index())
                {
                    let bounds = view_rect(index.size().map(f64::from))?;
                    area.clipped(&SkPath::rect(bounds, None)).is_some()
                } else {
                    false
                };
                if covered {
                    self.hits.push(self.path.clone());
                }
                return Ok(());
            }
            scope.time = Some(Rc::new(source));
        }
        // The stack pops in reverse paint order. Child addresses count all
        // elements, including non-drawables such as masks and paints.
        let mut children = elements(node).enumerate();
        if let Some((element, geometry)) = shape {
            children.find(|&(_, n)| n == element);
            pending.push(PickStep {
                action: Pick::Geometry(element, geometry),
                node,
                depth: self.path.len(),
                area: area.clone(),
                scope: scope.clone(),
            });
        }
        for (index, child) in children.filter(|&(_, n)| is_drawable(n)) {
            pending.push(PickStep {
                action: Pick::Owner(index),
                node: child,
                depth: self.path.len(),
                area: area.clone(),
                scope: scope.clone(),
            });
        }
        Ok(())
    }
}

#[cfg(feature = "host-audio")]
fn mask_covers(ctx: &PictureContext<'_>, mask: Element<'_, '_>, point: Point) -> Result<bool> {
    if ctx.string(mask, "type", "")? == "geometry" {
        let source =
            child(mask, "shape").with_context(|| ctx.error(mask, "mask needs one shape"))?;
        return Ok(geometry_path(ctx, source)?.contains(point));
    }
    let reader = RefCell::default();
    let ctx = PictureContext {
        reader: Some(&reader),
        ..*ctx
    };
    let coverage =
        super::path::rasterize_in([1, 1], [0; 2], Some(ColorSpace::new_srgb()), |canvas| {
            canvas.clear(Color::WHITE);
            canvas.translate((0.5 - point.x, 0.5 - point.y));
            draw_mask(canvas, &ctx, mask)
        })?;
    Ok(coverage.rgba[3] > 0)
}

#[cfg(feature = "host-audio")]
fn selected<'a, 'input, T>(
    ctx: &PictureContext<'_>,
    parent: Element<'a, 'input>,
    path: &[usize],
    world: &Matrix,
    visit: impl FnOnce(
        &PictureContext<'_>,
        Element<'_, '_>,
        &Matrix,
        Matrix,
        Option<&ExactTime>,
    ) -> Result<Option<T>>,
) -> Result<Option<T>> {
    let mut parent = parent;
    let mut world = *world;
    let mut scope = DrawableScope::default();
    for (depth, &index) in path.iter().enumerate() {
        let ctx = &scope.context(ctx);
        let Some(node) = elements(parent).nth(index).filter(|&n| is_drawable(n)) else {
            return Ok(None);
        };
        let source = if node.has_tag_name("sequence") {
            let Some(source) = ctx.placement_time(node)? else {
                return Ok(None);
            };
            Some(source)
        } else {
            None
        };
        let Some(local) = transform(ctx, node)? else {
            return Ok(None);
        };
        if ctx.scalar(node, "opacity", 1.)? == 0. {
            return Ok(None);
        }
        let matrix = Matrix::concat(&world, &local);
        if depth + 1 == path.len() {
            return visit(ctx, node, &world, matrix, source.as_ref());
        }
        if node.has_tag_name("shape") {
            let geometry = geometry::resolve(ctx, geometry::element(node)?, false)?;
            scope.host = Some(Rc::new(attach::Host::shape(&geometry)));
        } else if let Some(source) = source {
            scope.time = Some(Rc::new(source));
        }
        parent = node;
        world = matrix;
    }
    Ok(None)
}

fn drawable_bounds(ctx: &PictureContext<'_>, node: Element<'_, '_>) -> Result<Option<Rect>> {
    drawable_bounds_for(ctx, node, None)
}

fn drawable_bounds_for(
    ctx: &PictureContext<'_>,
    node: Element<'_, '_>,
    device: Option<M44>,
) -> Result<Option<Rect>> {
    // A child's local rectangle must include its descendants before it is
    // mapped back into its parent. Keep unfinished unions on the heap.
    let mut parents = Vec::new();
    let mut current = (node, device, DrawableScope::default());
    loop {
        let (node, mut device, mut scope) = current;
        let sampled = scope.context(ctx);
        let (mut bounds, host) = own_bounds(&sampled, node, device.as_ref())?;
        if let Some(host) = host {
            scope.host = Some(Rc::new(host));
        }
        let mut children = elements(node).filter(|&child| is_drawable(child));
        loop {
            if let Some(child) = children.next() {
                let sampled = scope.context(ctx);
                let mut inner = scope.clone();
                if child.has_tag_name("sequence") {
                    let Some(source) = sampled.placement_time(child)? else {
                        continue;
                    };
                    inner.time = Some(Rc::new(source));
                }
                let Some(pose) = transform(&sampled, child)? else {
                    continue;
                };
                if sampled.scalar(child, "opacity", 1.)? == 0. {
                    continue;
                }
                let child_device = device
                    .as_ref()
                    .map(|device| M44::concat(device, &M44::from(&pose)));
                parents.push((bounds, children, scope, device, pose));
                current = (child, child_device, inner);
                break;
            }
            let Some((mut parent, siblings, outer, parent_device, pose)) = parents.pop() else {
                return Ok((!bounds.is_empty()).then_some(bounds));
            };
            if !bounds.is_empty() {
                parent.join(if parent_device.is_some() {
                    bounds
                } else {
                    pose.map_rect(bounds).0
                });
            }
            bounds = parent;
            children = siblings;
            scope = outer;
            device = parent_device;
        }
    }
}

fn own_bounds(
    ctx: &PictureContext<'_>,
    node: Element<'_, '_>,
    device: Option<&M44>,
) -> Result<(Rect, Option<attach::Host>)> {
    let mut bounds = Rect::default();
    let geometry = node
        .has_tag_name("shape")
        .then(|| geometry::resolve(ctx, geometry::element(node)?, false))
        .transpose()?;
    if let Some(geometry) = &geometry {
        bounds = if device.is_some() {
            geometry.paint_bounds
        } else {
            geometry
                .host_bounds
                .unwrap_or_else(|| geometry.path.compute_tight_bounds())
        };
        for stroke in elements(node).filter(|n| n.has_tag_name("stroke")) {
            bounds.join(geometry::stroke(ctx, stroke, geometry)?.compute_tight_bounds());
        }
    }
    if let Some(href) = node.unqualified_attribute("href") {
        if let Some(file) = ctx.file.references.get(href) {
            bounds.join(view_rect(file.viewport.unwrap_or(ctx.viewport))?);
        } else if let Some(picture) = ctx.file.media.get(href)
            && let Some(size) = picture.size_at(ctx.sample.time)?
        {
            bounds.join(view_rect(size.map(f64::from))?);
        }
    }
    if let Some(device) = device {
        ensure!(bounds.is_finite(), "nonfinite painted bounds");
        if !bounds.is_empty() {
            // Canvas concatenates its matrices before drawing geometry. Mapping
            // rectangles one ancestor at a time can round away visible detail.
            bounds = device.to_m33().map_rect(bounds).0;
            ensure!(
                bounds.is_finite() && !bounds.is_empty(),
                "invalid painted bounds"
            );
        }
    }
    Ok((bounds, geometry.as_ref().map(attach::Host::shape)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str, fonts: &[(&str, u16, &Path)]) -> Result<Scene> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ncf");
        let doc = Arc::new(NcfDocument::open(&root.join(name))?);
        let dir = tempfile::tempdir()?;
        let mut bindings = Vec::new();
        for (index, (family, weight, path)) in fonts.iter().enumerate() {
            let file = format!("face-{index}.ttf");
            std::fs::copy(path, dir.path().join(&file))?;
            bindings.push(serde_json::json!({ "family": family, "weight": weight, "path": file }));
        }
        std::fs::write(
            dir.path().join("ncf-fonts.json"),
            serde_json::to_vec(&bindings)?,
        )?;
        let fonts = FontBindings::load(dir.path(), &mut |_| {})?;
        Scene::prepare(
            doc,
            Arc::new(fonts),
            &mut |path| NcfDocument::open(path).map(Arc::new),
            &mut |_| {},
        )
    }

    fn pixel(raster: &Raster, x: usize, y: usize) -> [u8; 4] {
        let at = (y * raster.size[0] as usize + x) * 4;
        raster.rgba[at..at + 4].try_into().unwrap()
    }

    fn source(xml: &str) -> Result<Scene> {
        let document = Arc::new(NcfDocument::parse(
            PathBuf::from("test.nothing"),
            xml.to_owned(),
        )?);
        Scene::prepare(
            document,
            Arc::default(),
            &mut |_| unreachable!(),
            &mut |_| {},
        )
    }

    const LAYERS: &str = r##"<scene width="8" height="8" frame-rate="24" xmlns:h="urn:host">
        <group>
          <shape order="1">
            <rect width="8" height="8" anchor-u="0" anchor-v="0"/>
            <fill><paint><solid color="#FF0000FF"/></paint></fill>
          </shape>
          <shape>
            <rect width="8" height="8" anchor-u="0" anchor-v="0"/>
            <fill><paint><solid color="#0000FFFF"/></paint></fill>
          </shape>
        </group>
    </scene>"##;
    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];

    fn center_pixel(scene: &Scene, frame: u32) -> Result<[u8; 4]> {
        let ([width, _], bytes) = scene.paint_rig_cpu(frame, FrameRate(24, 1))?;
        let index = (4 * (4 * width + 4)) as usize;
        Ok(bytes[index..index + 4].try_into().unwrap())
    }

    #[test]
    fn rig_order_is_a_picture_input_only_in_documents_using_motion() -> Result<()> {
        let legacy = source(LAYERS)?;
        let metadata = source(
            &LAYERS
                .replace("order=", "h:id='tag' weight='heavy' order=")
                .replace("order=\"1\"", "order='first'"),
        )?;
        assert_eq!(legacy, metadata);
        assert_eq!(center_pixel(&legacy, 0)?, BLUE);
        assert_eq!(center_pixel(&metadata, 0)?, BLUE);

        let named = LAYERS.replace("<group>", "<group id='body'>");
        let front = source(&named)?;
        let back = source(&named.replace("order=\"1\"", "order='-1'"))?;
        assert_ne!(front, back);
        assert_eq!(center_pixel(&front, 0)?, RED);
        assert_eq!(center_pixel(&back, 0)?, BLUE);
        let namespaced = source(&named.replace("order=", "h:order="))?;
        assert_eq!(center_pixel(&namespaced, 0)?, BLUE);

        let keyed = source(&LAYERS.replace(
            "<shape order=\"1\">",
            r#"<shape><animate attributeName="order" fill="freeze">
                 <key frame="0" value="-1" ease="linear"/>
                 <key frame="2" value="1"/>
               </animate>"#,
        ))?;
        assert_eq!(center_pixel(&keyed, 0)?, BLUE);
        assert_eq!(center_pixel(&keyed, 1)?, BLUE);
        assert_eq!(center_pixel(&keyed, 2)?, RED);
        Ok(())
    }

    #[test]
    fn rig_performance_names_preserve_legacy_picture_identity() -> Result<()> {
        let fields =
            r#"action="menu" inputs="label" rate="fast" fade-in="yes" fade-out="no" axis="z""#;
        for group in ["<group>", "<group id='body'>"] {
            let plain = LAYERS.replace("<group>", group);
            let labeled = plain.replace("<shape ", &format!("<shape {fields} "));
            assert_eq!(source(&plain)?, source(&labeled)?);

            let animated = plain.replace(
                group,
                &format!(
                    r#"{group}<animate attributeName="translate-x">
                    <key frame="0" value="0" ease="linear"/><key frame="2" value="4"/>
                </animate>"#
                ),
            );
            let labeled = animated.replace("<animate ", r#"<animate action="menu" "#);
            assert_eq!(source(&animated)?, source(&labeled)?);
        }
        Ok(())
    }

    #[test]
    fn rig_detection_is_local_to_each_referenced_document() -> Result<()> {
        let placement = r#"<scene width="8" height="8" frame-rate="24">
            <group><sequence href="child.nothing" begin="0f" dur="1s" source-start="0s"/></group>
        </scene>"#;
        let named = |src: &str| src.replace("<group>", "<group id='body'>");
        for (outer, child, expected) in [
            (placement.to_owned(), named(LAYERS), RED),
            (named(placement), LAYERS.to_owned(), BLUE),
        ] {
            let scene = Scene::prepare(
                Arc::new(NcfDocument::parse("outer.nothing", outer)?),
                Arc::default(),
                &mut |path| NcfDocument::parse(path, child.clone()).map(Arc::new),
                &mut |_| {},
            )?;
            assert_eq!(center_pixel(&scene, 0)?, expected);
        }
        Ok(())
    }

    #[test]
    fn rig_clips_follow_locators_and_collapse_with_their_owners() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/clips/located.nothing");
        let mesh = r#"<mesh id="skin" href="half.png" opacity="0"
                points="0,0 20,0 20,20 0,20" triangles="0 1 2 0 2 3"/>"#;
        let owner = r##"<shape u="0.5">
              <rect width="20" height="20" anchor-u="0" anchor-v="0"/>
              <fill><paint><solid color="#0000FFFF"/></paint></fill>
              <clip by="skin"/>
            </shape>"##;
        // All three branches place the hidden mesh at x=20. The last one
        // measures the containing shape, whose width differs from the scene.
        let fixed = owner.replace("u=\"0.5\"", "translate-x=\"20\"");
        let direct = format!(r#"<group translate-x="20">{mesh}</group>{owner}"#);
        let hidden = format!(r#"<group u="0.5" opacity="0">{mesh}</group>{fixed}"#);
        let attached = format!(
            r#"<shape>
            <rect width="20" height="20" anchor-u="0" anchor-v="0"/>
            <sequence begin="0f" dur="2f" source-start="0s">
              <warp x="0" y="0" width="40" height="20" columns="1" rows="1">
                <group u="1">{mesh}</group>
              </warp>
              {fixed}
            </sequence>
        </shape>"#
        );
        let collapsed = format!(r#"<group scale-x="0">{direct}</group>"#);
        for (body, expected) in [
            (direct, BLUE),
            (hidden, BLUE),
            (attached, BLUE),
            (collapsed, [255; 4]),
        ] {
            let xml = format!(
                r##"<scene width="40" height="20" frame-rate="24"
                background="#FFFFFFFF">{body}</scene>"##
            );
            let scene = Scene::prepare(
                Arc::new(NcfDocument::parse(&path, xml)?),
                Arc::default(),
                &mut |_| unreachable!(),
                &mut |_| {},
            )?;
            let (_, bytes) = scene.paint_rig_cpu(0, FrameRate(24, 1))?;
            let index = 4 * (5 * 40 + 25);
            assert_eq!(&bytes[index..index + 4], &expected, "{body}");
        }
        Ok(())
    }

    #[test]
    fn rig_collapsed_backdrop_masks_preserve_sample_errors() -> Result<()> {
        for backdrop in [
            "",
            r#"<backdrop-filter><blur sigma="2"/></backdrop-filter>"#,
        ] {
            let xml = format!(
                r##"<scene width="8" height="8" frame-rate="24" background="#FFFFFFFF">
                  <group scale-x="0">
                    <morph id="lean" weight="1"/>
                    {backdrop}
                    <mask type="geometry"><shape><rect width="8" height="8"/></shape></mask>
                    <shape>
                      <morph-target morph="lean" skew-x="45"/>
                      <rect width="8" height="8"/>
                      <fill><paint><solid color="#000000FF"/></paint></fill>
                    </shape>
                  </group>
                </scene>"##
            );
            assert_eq!(center_pixel(&source(&xml)?, 0)?, [255; 4]);
            let invalid = source(&xml.replace("weight=\"1\"", "weight=\"2\""))?;
            let error = center_pixel(&invalid, 0).unwrap_err();
            assert!(format!("{error:#}").contains("skew-x reaches 90 at frame 0"));
        }
        Ok(())
    }

    #[test]
    fn rig_scatter_uses_the_deformed_contour() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/brush-strokes/scatter.nothing");
        // The second copy is centered at x=30 and inks its leading half.
        // Moving the contour must also move the high-precision scatter path.
        for (kind, rest, target) in [
            ("line", "x1='10' y1='12' x2='50' y2='12'", "y1='48' y2='48'"),
            ("path", "d='M10 12L50 12'", "d='M10 48L50 48'"),
            ("polyline", "points='10,12 50,12'", "points='10,48 50,48'"),
            (
                "polygon",
                "points='10,12 50,12 50,24 10,24'",
                "points='10,48 50,48 50,60 10,60'",
            ),
        ] {
            let xml = format!(
                r##"<scene width="64" height="64" frame-rate="24" background="#FFFFFFFF">
                  <group>
                    <morph id="move" weight="1"/>
                    <shape>
                      <{kind} {rest}><morph-target morph="move" {target}/></{kind}>
                      <stroke stroke-width="10">
                        <brush type="scatter" href="./assets/tip.svg" spacing="20"/>
                        <paint><solid color="#000000FF"/></paint>
                      </stroke>
                    </shape>
                  </group>
                </scene>"##
            );
            let scene = Scene::prepare(
                Arc::new(NcfDocument::parse(&path, xml)?),
                Arc::default(),
                &mut |_| unreachable!(),
                &mut |_| {},
            )?;
            let (size, rgba) = scene.paint_rig_cpu(0, FrameRate(24, 1))?;
            let raster = Raster {
                size,
                origin: [0; 2],
                rgba,
            };
            assert_eq!(pixel(&raster, 35, 12), [255; 4], "{kind}");
            assert_eq!(pixel(&raster, 35, 48), [0, 0, 0, 255], "{kind}");
        }
        Ok(())
    }

    #[test]
    fn deeply_grouped_scene_preserves_transforms_and_sibling_state() -> Result<()> {
        const DEPTH: usize = 8192;
        let scene = source(&format!(
            r##"<scene width="12" height="8">
                <group translate-x="4" opacity="0.5">{}<shape translate-x="2" translate-y="2">
                    <rect width="2" height="2"/>
                    <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                </shape>{}</group>
                <shape translate-x="2" translate-y="2">
                    <rect width="2" height="2"/>
                    <fill><paint><solid color="#FF0000FF"/></paint></fill>
                </shape>
            </scene>"##,
            "<group>".repeat(DEPTH),
            "</group>".repeat(DEPTH),
        ))?;
        let raster = scene.paint_frame(
            [12, 8],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::new(VideoReader::default()),
            None,
        )?;
        assert_eq!(pixel(&raster, 2, 2), [255, 0, 0, 255]);
        assert!((127..=128).contains(&pixel(&raster, 6, 2)[3]));
        #[cfg(feature = "host-audio")]
        {
            let time = ncf::frame_time(0, 24, 1);
            let hits = scene.pick(
                [12, 8],
                &time,
                true,
                PickArea::Point(Point::new(6., 2.)),
                false,
            )?;
            assert_eq!(hits, vec![vec![0; DEPTH + 2]]);
            assert!(
                scene
                    .editor_pose([12, 8], &time, &hits[0], true, None)?
                    .is_some()
            );
        }
        Ok(())
    }

    #[test]
    fn painted_masks_can_own_deeply_nested_masks() -> Result<()> {
        const DEPTH: usize = 512;
        for (blend, filter) in [
            ("normal", ""),
            ("pass-through", ""),
            (
                "normal",
                r#"<backdrop-filter><blur sigma="1"/></backdrop-filter>"#,
            ),
        ] {
            let shape = format!(
                r##"<shape blend-mode="{blend}"><rect width="8" height="8"/>
                <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                {filter}<mask type="alpha">"##
            );
            let scene = source(&format!(
                r##"<scene width="4" height="4">{}<shape>
                <rect width="4" height="4"/>
                <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
            </shape>{}</scene>"##,
                shape.repeat(DEPTH),
                "</mask></shape>".repeat(DEPTH),
            ))?;
            let raster = scene.paint_frame(
                [4, 4],
                SampleTime::at(0, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::new(VideoReader::default()),
                None,
            )?;
            assert_eq!(pixel(&raster, 1, 1), [255; 4]);
            assert_eq!(pixel(&raster, 3, 3), [0; 4]);
        }
        Ok(())
    }

    #[test]
    fn rectangle_registration_defaults_to_center_on_each_omitted_axis() -> Result<()> {
        let scene = fixture("conformance/boxed-geometry/centered-rectangle.nothing", &[])?;
        let reader = RefCell::new(VideoReader::default());
        for (frame, moving) in [
            (0, (26..38, 20..28)),
            (4, (28..36, 18..30)),
            (8, (28..36, 14..34)),
        ] {
            let raster = scene.paint_frame(
                [80, 56],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &reader,
                None,
            )?;
            let boxes = [moving, (56..66, 8..14), (56..66, 21..27), (51..61, 40..46)];
            for y in 0..56 {
                for x in 0..80 {
                    let white = boxes
                        .iter()
                        .any(|(xs, ys)| xs.contains(&x) && ys.contains(&y));
                    assert_eq!(
                        pixel(&raster, x, y),
                        if white { [255; 4] } else { [0; 4] },
                        "frame {frame} at ({x}, {y})"
                    );
                }
            }
        }
        Ok(())
    }

    #[test]
    fn boxed_clearance_resizes_about_the_sampled_anchor() -> Result<()> {
        let scene = fixture("conformance/boxed-geometry/clearance.nothing", &[])?;
        let reader = RefCell::new(VideoReader::default());
        for (frame, edges) in [
            (0, [[56, 88], [56, 88]]),
            (4, [[36, 84], [40, 88]]),
            (8, [[16, 80], [24, 88]]),
            (0, [[56, 88], [56, 88]]),
        ] {
            let raster = scene.paint_frame(
                [112, 48],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &reader,
                None,
            )?;
            for (y, [left, right]) in [12, 36].into_iter().zip(edges) {
                for (x, rgba) in [
                    (left - 1, [0; 4]),
                    (left, [255, 128, 64, 255]),
                    (right - 1, [255, 128, 64, 255]),
                    (right, [0; 4]),
                ] {
                    assert_eq!(pixel(&raster, x, y), rgba, "frame {frame} ({x}, {y})");
                }
            }
        }
        Ok(())
    }

    #[test]
    fn boxed_ellipse_tracks_preserve_unlocated_and_degenerate_attachments() -> Result<()> {
        let scene = fixture("conformance/boxed-geometry/rotated-ellipse.nothing", &[])?;
        let reader = RefCell::new(VideoReader::default());
        for (frame, blue_y, orange) in [
            (0, 36, None),
            (4, 52, Some(44)),
            (8, 52, Some(36)),
            (0, 36, None),
        ] {
            let raster = scene.paint_frame(
                [80, 80],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &reader,
                None,
            )?;
            assert_eq!(pixel(&raster, 64, 24), [255; 4]);
            assert_eq!(pixel(&raster, 60, blue_y), [0, 128, 255, 255]);
            if let Some(y) = orange {
                assert_eq!(pixel(&raster, 60, y), [255, 128, 64, 255]);
            } else {
                assert_eq!(pixel(&raster, 60, 40), [0; 4]);
            }
        }
        Ok(())
    }

    #[test]
    fn collapsed_boxed_geometry_keeps_its_directed_attachment_contour() -> Result<()> {
        let scene = source(
            r##"<scene width="80" height="64" frame-rate="24">
              <shape>
                <rect width="0" height="40" anchor-v="0.5" offset-x="12" offset-y="32"/>
                <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                <shape along="0.25" orient="auto">
                  <rect anchor-u="0" anchor-v="0" width="8" height="4" offset-y="-2"/>
                  <fill><paint><solid color="#FF0000FF"/></paint></fill>
                </shape>
              </shape>
              <shape>
                <ellipse rx="0" ry="20" offset-x="64" offset-y="32"/>
                <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                <shape along="1.125">
                  <circle r="3"/>
                  <fill><paint><solid color="#0080FFFF"/></paint></fill>
                </shape>
              </shape>
            </scene>"##,
        )?;
        let raster = scene.paint_frame(
            [80, 64],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::new(VideoReader::default()),
            None,
        )?;
        assert_eq!(pixel(&raster, 12, 38), [255, 0, 0, 255]);
        assert_eq!(pixel(&raster, 17, 32), [0; 4]);
        assert_eq!(pixel(&raster, 12, 12), [0; 4]);
        assert_eq!(pixel(&raster, 64, 42), [0, 128, 255, 255]);
        assert_eq!(pixel(&raster, 64, 12), [0; 4]);
        Ok(())
    }

    #[cfg(feature = "host-audio")]
    #[test]
    fn boxed_spatial_editor_pose_matches_pick_and_scopes_patches_to_sample_time() -> Result<()> {
        let xml = r##"<scene width="100" height="100" camera="shot" frame-rate="24">
          <camera id="shot" projection="perspective" clip-near="10"/>
          <plane translate-z="-100" rotate-y="30">
            <shape translate-x="4">
              <rect width="16" height="12" anchor-u="0.5" anchor-v="0.5"/>
              <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
            </shape>
          </plane>
        </scene>"##;
        let scene = source(xml)?;
        let first = ncf::frame_time(0, 24, 1);
        let next = ncf::frame_time(1, 24, 1);
        let mut patch = ArtworkPatch::default();
        let path = scene.file.doc.path();
        let shape_byte = xml.find("<shape").unwrap();
        let rect_byte = xml.find("<rect").unwrap();
        let mut pose = [None; POSE_ATTRIBUTES.len()];
        pose[0] = Some(10.);
        patch.add(path, shape_byte, 1, pose);
        patch.add_boxed_geometry(path, rect_byte, 1, [Some(20.), None]);
        patch.scope_to_time(path, first.clone());
        let at = |time| -> Result<EditorPose> {
            scene
                .editor_pose([100, 100], time, &[1, 0], true, Some(&patch))?
                .context("missing projected pose")
        };
        let patched = at(&first)?;
        let boxed = patched.boxed.context("missing boxed geometry")?;
        assert_eq!(boxed.size, [20., 12.]);
        assert_eq!(boxed.anchor, [0.5; 2]);
        assert_eq!(boxed.offset, [0.; 2]);
        assert_eq!(patched.values[0], 10.);
        assert!(patched.matrix.has_perspective());
        let ordinary = at(&next)?;
        assert_eq!(
            ordinary.boxed.context("missing boxed geometry")?.size,
            [16., 12.]
        );
        assert_eq!(ordinary.values[0], 4.);
        let center = ordinary.matrix.map_point(Point::new(0., 0.));
        assert_eq!(
            scene.pick([100, 100], &next, true, PickArea::Point(center), false)?,
            vec![vec![1, 0]]
        );
        Ok(())
    }

    #[cfg(feature = "host-audio")]
    #[test]
    fn perspective_picks_on_the_central_ray_in_depth_order() -> Result<()> {
        let scene = source(
            r##"<scene width="100" height="100" camera="shot">
            <camera id="shot" projection="perspective" position-x="0" position-y="0" position-z="0" clip-near="10"/>
            <plane translate-z="-100" rotate-y="30"><shape><rect width="16" height="16"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape></plane>
            <plane translate-z="-200"><shape><rect width="40" height="40"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape></plane>
            <plane translate-z="-5"><shape><rect width="16" height="16"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape></plane>
        </scene>"##,
        )?;
        for query in [
            PickArea::Point(Point::new(50., 50.)),
            PickArea::Region(SkPath::rect(Rect::from_xywh(49., 49., 2., 2.), None)),
        ] {
            assert_eq!(
                scene.pick([100, 100], &ncf::frame_time(0, 24, 1), true, query, false)?,
                vec![vec![1, 0], vec![2, 0]]
            );
        }
        Ok(())
    }

    #[test]
    fn perspective_focus_tracks_preserve_framing_and_swap_sharp_stripes() -> Result<()> {
        let scene = source(
            r##"<scene width="120" height="60" frame-rate="24" camera="shot"
                       meters-per-unit="0.001" background="#000000FF">
              <camera id="shot" projection="perspective"
                      position-x="0" position-y="0" position-z="0"
                      focal-length-mm="36" sensor-width-mm="36" f-stop="1" focus-distance="100">
                <animate attributeName="focus-distance" fill="freeze">
                  <key frame="0" value="100" ease="linear"/>
                  <key frame="24" value="200"/>
                </animate>
              </camera>
              <plane translate-x="-20" translate-z="-100">
                <shape>
                  <rect width="3" height="30"/>
                  <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                </shape>
              </plane>
              <plane translate-x="40" translate-z="-200">
                <shape>
                  <rect width="6" height="60"/>
                  <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                </shape>
              </plane>
            </scene>"##,
        )?;
        let reader = RefCell::new(VideoReader::default());
        let draw = |frame| {
            scene.paint_frame(
                [120, 60],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &reader,
                None,
            )
        };
        let far = draw(24)?;
        let near = draw(0)?;
        let midpoint = draw(12)?;
        assert!(pixel(&near, 36, 30)[0] > 245);
        assert!(pixel(&far, 84, 30)[0] > 245);
        assert!(pixel(&near, 84, 30)[0] < 225);
        assert!(pixel(&far, 36, 30)[0] < 225);
        assert_eq!(pixel(&near, 39, 30), [0, 0, 0, 255]);
        assert_eq!(pixel(&far, 87, 30), [0, 0, 0, 255]);
        assert!(pixel(&midpoint, 39, 30)[0] > 0);
        assert!(pixel(&midpoint, 82, 30)[0] > 0);
        assert_eq!(scene.static_prefix(), 0);
        assert_eq!(scene.held_prefix(&ArtworkPatch::default()), 0);
        assert_eq!(draw(24)?.rgba, far.rgba);
        Ok(())
    }

    #[test]
    fn perspective_planes_clip_and_exchange_visibility_across_the_picture() -> Result<()> {
        let scene = source(
            r##"<scene width="80" height="40" camera="shot" background="#000000FF">
              <camera id="shot" projection="perspective"
                      position-x="0" position-y="0" position-z="0"
                      focal-length-mm="36" sensor-width-mm="36"
                      clip-near="10" clip-far="24"/>
              <plane translate-z="-20">
                <shape>
                  <rect width="200" height="200"/>
                  <fill><paint><solid color="#0000FFFF"/></paint></fill>
                </shape>
              </plane>
              <plane translate-z="-20" rotate-y="45">
                <shape>
                  <rect width="200" height="200"/>
                  <fill><paint><solid color="#FF0000FF"/></paint></fill>
                </shape>
              </plane>
              <plane translate-z="-7">
                <shape>
                  <rect width="200" height="200"/>
                  <fill><paint><solid color="#00FF00FF"/></paint></fill>
                </shape>
              </plane>
            </scene>"##,
        )?;
        let raster = scene.paint_frame(
            [80, 40],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        assert_eq!(pixel(&raster, 12, 20), [255, 0, 0, 255]);
        assert_eq!(pixel(&raster, 62, 20), [0, 0, 255, 255]);
        Ok(())
    }

    #[test]
    fn perspective_finite_artwork_stays_sharp_on_a_plane_extending_to_the_horizon() -> Result<()> {
        let scene = source(
            r##"<scene width="600" height="600" camera="shot">
              <camera id="shot" projection="perspective"
                      position-x="0" position-y="0" position-z="0"
                      focal-length-mm="36" sensor-width-mm="36"
                      focus-distance="1000" f-stop="4"/>
              <plane translate-z="-1000" rotate-y="80">
                <shape>
                  <rect width="240" height="2"/>
                  <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                </shape>
              </plane>
            </scene>"##,
        )?;
        let raster = scene.paint_frame(
            [600, 600],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        assert!(pixel(&raster, 300, 299)[3] > 100);
        assert_eq!(pixel(&raster, 300, 297)[3], 0);
        Ok(())
    }

    #[test]
    fn perspective_backdrop_preserves_paint_outside_the_camera_viewport() -> Result<()> {
        let render = |camera_x| {
            source(&format!(
                r##"<scene width="64" height="32" camera="shot">
                  <camera id="shot" projection="perspective"
                          position-x="{camera_x}" position-y="0" position-z="0"
                          focal-length-mm="36" sensor-width-mm="36"/>
                  <plane translate-z="-64">
                    <shape>
                      <rect anchor-u="0" anchor-v="0" offset-x="-16" offset-y="-20" width="14" height="40"/>
                      <fill><paint><solid color="#FF0000FF"/></paint></fill>
                    </shape>
                    <group scale-x="2">
                      <shape><rect anchor-u="0" anchor-v="0" offset-y="-15" width="16" height="30"/>
                        <backdrop-filter><blur sigma="2"/></backdrop-filter>
                      </shape>
                    </group>
                  </plane>
                </scene>"##,
            ))?
            .paint_frame(
                [64, 32],
                SampleTime::at(0, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::default(),
                None,
            )
        };
        let centered = pixel(&render(0)?, 32, 16);
        let edge = pixel(&render(32)?, 0, 16);
        assert!(centered[3] > 16);
        assert_eq!(edge, centered);
        Ok(())
    }

    #[test]
    fn single_fill_uses_the_completed_text_outline() -> Result<()> {
        let arithmetic = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/attached-drawables/arithmetic.ttf");
        let serif = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/fonts/PT_Serif/PTSerif-Regular.ttf");
        let scene = fixture(
            "conformance/fonts/caption.nothing",
            &[
                ("NCF Arithmetic", 400, &arithmetic),
                ("PT Serif", 400, &serif),
            ],
        )?;
        scene.visit_base_text(&scene.file, |ctx, node| {
            let geometry = text::geometry(ctx, node, true)?;
            assert!(!geometry.path.is_empty());
            assert_eq!(geometry.fills.len(), 1);
            assert_eq!(
                geometry.fills[0].0.generation_id(),
                geometry.path.generation_id()
            );
            Ok(())
        })
    }

    #[cfg(feature = "host-audio")]
    #[test]
    fn plain_edit_uses_painted_wraps_exact_timing_and_draft_glyphs() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let font = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/fonts/PT_Serif/PTSerif-Regular.ttf");
        std::fs::copy(font, folder.path().join("bound.ttf"))?;
        std::fs::write(
            folder.path().join("ncf-fonts.json"),
            r#"[{"family":"Bound","weight":400,"path":"bound.ttf"}]"#,
        )?;
        let fonts = Arc::new(FontBindings::load(folder.path(), &mut |_| {})?);
        let doc = Arc::new(NcfDocument::parse(
            folder.path().join("main.nothing"),
            r##"<scene width="160" height="150" frame-rate="24">
              <group translate-x="12" translate-y="6">
                <sequence begin="2f" dur="4f" source-start="0s" translate-x="4">
                  <shape>
                    <text x="70" y="42" font-family="Bound" font-size="22"
                      text-anchor="middle" inline-size="45" line-height="30">AB&#9;CD&#10;</text>
                    <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                  </shape>
                </sequence>
              </group>
            </scene>"##
                .into(),
        )?);
        let prepare = |doc: Arc<NcfDocument>| {
            Scene::prepare(
                doc,
                Arc::clone(&fonts),
                &mut |_| unreachable!(),
                &mut |_| {},
            )
        };
        let scene = prepare(Arc::clone(&doc))?;
        let viewport = [160, 150];
        let layer = [0, 0, 0];
        let inactive = ncf::frame_time(1, 24, 1);
        assert!(
            scene
                .editor_text(viewport, &inactive, &layer, true, None)?
                .is_none()
        );
        let active = ncf::frame_time(2, 24, 1);
        let editor = scene
            .editor_text(viewport, &active, &layer, true, None)?
            .unwrap();
        assert_eq!(editor.text, "AB\tCD\n");
        assert_eq!(
            editor.matrix.map_point(Point::new(0., 0.)),
            Point::new(16., 6.)
        );
        assert_eq!(editor.layout.bounds()[0], 47.5);
        let first = editor.layout.caret(TextPosition::default());
        let second = editor.layout.caret(TextPosition {
            offset: 3,
            affinity: TextAffinity::Downstream,
        });
        let upstream = editor.layout.caret(TextPosition {
            offset: 3,
            affinity: TextAffinity::Upstream,
        });
        let blank = editor.layout.caret(TextPosition {
            offset: 6,
            affinity: TextAffinity::Downstream,
        });
        assert!((second[0][1] - first[0][1] - 30.).abs() < 0.01);
        assert_eq!(upstream[0][1], first[0][1]);
        assert!((blank[0][1] - second[0][1] - 30.).abs() < 0.01);
        assert_eq!(editor.layout.line_at(first[0]), 0..3);
        assert_eq!(editor.layout.line_at(second[0]), 3..6);
        let tab = editor.layout.selection(2..3);
        assert!(tab.len() == 1 && tab[0][0] < tab[0][2]);
        let replacement = "XY";
        let mut patch = ArtworkPatch::default();
        let text_path = [0, 0, 0, 0];
        let xml = doc.xml();
        let owner = ncf::node_at(&xml, &text_path)?;
        patch.add_copy(doc.path(), owner.range().start, 0, replacement.into());
        let render = |scene: &Scene, patch: Option<&ArtworkPatch>| {
            scene.paint_frame(
                viewport,
                SampleTime::at(2, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::default(),
                patch,
            )
        };
        let accepted = render(&scene, None)?;
        let draft = render(&scene, Some(&patch))?;
        let committed = prepare(Arc::new(doc.edit_copy(&text_path, replacement)?))?;
        assert_ne!(accepted.rgba, draft.rgba);
        assert_eq!(draft.rgba, render(&committed, None)?.rgba);
        assert_eq!(accepted.rgba, render(&scene, None)?.rgba);
        assert!(
            scene
                .editor_text(viewport, &active, &layer, true, Some("界"))?
                .is_some()
        );
        Ok(())
    }

    #[test]
    fn font_inventory_reports_base_overrides_and_animated_family_keys() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        std::fs::write(
            root.join("arithmetic.ttf"),
            include_bytes!("../../../../ncf/conformance/attached-drawables/arithmetic.ttf"),
        )?;
        std::fs::write(
            root.join("ncf-fonts.json"),
            r#"[{"family":"NCF Arithmetic","weight":400,"path":"arithmetic.ttf"}]"#,
        )?;
        let document = NcfDocument::parse(
            root.join("test.nothing"),
            r#"<scene width="20" height="20" frame-rate="24">
<shape>
<text font-family="Missing Typeface" font-size="12">A<span>B</span>
<span font-weight="700">C</span><span font-family="NCF Arithmetic" font-weight="700">D</span>
<animate attributeName="font-family">
<key frame="0" value="NCF Arithmetic" ease="hold"/>
<key frame="1" value="Animated Typeface"/>
</animate>
</text>
</shape>
</scene>"#
                .to_owned(),
        )?;
        let scene = Scene::prepare(
            Arc::new(document),
            Arc::new(FontBindings::load(root, &mut |_| {})?),
            &mut |_| unreachable!(),
            &mut |_| {},
        )?;
        let mut builder = FontReportBuilder::new(root);
        scene.collect_missing_fonts(&mut builder)?;
        let report = builder.finish();
        assert_eq!(report.missing_families.len(), 2);
        let animated = &report.missing_families[0];
        assert_eq!(animated.family, "Animated Typeface");
        assert_eq!(
            animated.uses,
            [crate::font_report::FontUse {
                file: "test.nothing".into(),
                line: 7,
                column: 1,
                element: "key".into(),
                weight: None,
                substitute: None,
            }]
        );
        let base = &report.missing_families[1];
        assert_eq!(base.family, "Missing Typeface");
        assert_eq!(base.uses.len(), 2);
        for (site, line, element, weight) in [
            (&base.uses[0], 3, "text", 400),
            (&base.uses[1], 4, "span", 700),
        ] {
            assert_eq!(site.file, Path::new("test.nothing"));
            assert_eq!((site.line, site.column), (line, 1));
            assert_eq!(site.element, element);
            assert_eq!(site.weight, Some(weight));
            assert_eq!(site.substitute.as_deref(), Some("NCF Arithmetic"));
        }
        Ok(())
    }

    #[test]
    fn source_font_inventory_reads_scenes_and_skips_media() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        std::fs::write(
            root.join("arithmetic.ttf"),
            include_bytes!("../../../../ncf/conformance/attached-drawables/arithmetic.ttf"),
        )?;
        std::fs::write(
            root.join("ncf-fonts.json"),
            r#"[{"family":"Bound","weight":400,"path":"arithmetic.ttf"}]"#,
        )?;
        let fonts = AuthoredFonts::new(Arc::new(FontBindings::load(root, &mut |_| {})?))?;
        let scene = Arc::new(NcfDocument::parse(
            root.join("master.nothing"),
            r#"<scene width="20" height="20" frame-rate="24">
<sequence href="./child.nothing" begin="0f" dur="1f" source-start="0s"/>
<sequence href="sub/../child.nothing" begin="0f" dur="1f" source-start="0s"/>
<sequence href="missing.mp4" begin="0f" dur="1f" source-start="0s"/>
<shape><rect width="20" height="20"/><fill><paint><image href="missing.png"/></paint></fill></shape>
</scene>"#
                .into(),
        )?);
        let child = root.join("child.nothing");
        std::fs::write(
            &child,
            r#"<scene><shape><text font-family="Missing" font-size="12">A</text></shape></scene>"#,
        )?;
        let mut builder = FontReportBuilder::new(root);
        let reads = std::cell::Cell::new(0);
        let mut load = |path: &Path| {
            assert_eq!(path, child);
            reads.set(reads.get() + 1);
            NcfDocument::open(path).map(Arc::new)
        };
        fonts.collect(Arc::clone(&scene), &mut load, &mut builder)?;
        assert_eq!(reads.get(), 1);
        let report = builder.finish();
        assert_eq!(report.missing_families[0].family, "Missing");
        assert_eq!(report.missing_families[0].uses.len(), 1);
        assert_eq!(
            report.missing_families[0].uses[0].file,
            Path::new("child.nothing")
        );

        std::fs::remove_file(&child)?;
        let error = fonts
            .collect(
                Arc::clone(&scene),
                &mut load,
                &mut FontReportBuilder::new(root),
            )
            .unwrap_err();
        let error = format!("{error:#}");
        assert!(error.contains("master.nothing:2:1 <sequence>"), "{error}");
        assert!(error.contains("child.nothing"), "{error}");

        std::fs::write(
            &child,
            r#"<scene frame-rate="24">
<sequence href="./master.nothing" begin="0f" dur="1f" source-start="0s"/>
</scene>"#,
        )?;
        let error = fonts
            .collect(scene, &mut load, &mut FontReportBuilder::new(root))
            .unwrap_err();
        let error = format!("{error:#}");
        assert!(error.contains("recursive NCF scene reference"), "{error}");
        assert!(error.contains("child.nothing:2:1 <sequence>"), "{error}");
        Ok(())
    }

    #[test]
    fn picture_identity_preserves_order_and_copy_and_ignores_xml_trivia() -> Result<()> {
        use std::hash::{DefaultHasher, Hash, Hasher};

        let a = source(
            r#"<scene width="20" height="20" xmlns:host="urn:host">
            <shape host:label="A" local-note="old">
              <text font-family="Bound" font-size="12">one two</text>
            </shape></scene>"#,
        )?;
        let b = source(
            r#"<!-- draft -->
          <scene height='20' width='20' xmlns:team='urn:host'>
            <shape local-note='new' team:label='B'><text font-size='12' font-family='Bound'>one<!-- comment -->&#32;two</text></shape>
          </scene>"#,
        )?;
        let changed_copy = source(
            r#"<scene width="20" height="20">
            <shape><text font-family="Bound" font-size="12">one  two</text></shape></scene>"#,
        )?;
        assert_ne!(a.document().source(), b.document().source());
        assert_eq!(a, b);
        let hash = |scene: &Scene| {
            let mut state = DefaultHasher::new();
            scene.hash(&mut state);
            state.finish()
        };
        assert_eq!(hash(&a), hash(&b));
        assert_ne!(a, changed_copy);
        let ordered = source(
            r#"<scene><shape><rect width="2" height="3"/></shape><shape><rect width="4" height="3"/></shape></scene>"#,
        )?;
        let swapped = source(
            r#"<scene><shape><rect width="4" height="3"/></shape><shape><rect width="2" height="3"/></shape></scene>"#,
        )?;
        assert_ne!(ordered, swapped);
        Ok(())
    }

    #[test]
    fn camera_cuts_and_pose_share_the_viewport_in_picture_pick_and_bounds() -> Result<()> {
        let scene = source(
            r##"<scene width="20" height="16" frame-rate="24" camera="wide" background="#0000FFFF">
          <camera id="wide"/>
          <camera id="close" center-x="5" center-y="4" zoom="2" roll="90">
            <animate attributeName="center-x" fill="freeze">
              <key frame="8" value="5" ease="linear"/><key frame="12" value="6"/>
            </animate>
          </camera>
          <animate attributeName="camera" fill="freeze">
            <key frame="0" value="wide" ease="hold"/><key frame="8" value="close"/>
          </animate>
          <shape><rect anchor-u="0" anchor-v="0" offset-x="6" offset-y="3" width="2" height="2"/>
            <fill><paint><solid color="#FF0000FF"/></paint></fill>
          </shape>
        </scene>"##,
        )?;
        let viewport = [20, 16];
        let fps = FrameRate(24, 1);
        let draw = |frame| {
            scene.paint_frame(
                viewport,
                SampleTime::at(frame, None, 0),
                fps,
                true,
                &RefCell::default(),
                None,
            )
        };
        let blue = [0, 0, 255, 255];
        let red = [255, 0, 0, 255];
        let wide = draw(7)?;
        let close = draw(8)?;
        let animated = draw(10)?;
        assert_eq!(pixel(&wide, 7, 4), red);
        assert_eq!(pixel(&close, 7, 4), blue);
        assert_eq!(pixel(&close, 10, 3), red);
        assert_eq!(pixel(&close, 10, 6), blue);
        assert_eq!(pixel(&animated, 10, 6), red);
        for raster in [wide, close, animated] {
            assert_eq!(pixel(&raster, 0, 0), blue);
        }
        #[cfg(feature = "host-audio")]
        {
            let time = ncf::frame_time(8, fps.0, fps.1);
            assert_eq!(
                scene.pick(
                    viewport,
                    &time,
                    true,
                    PickArea::Point(Point::new(10.5, 3.5)),
                    true
                )?,
                vec![vec![3]]
            );
            assert!(
                scene
                    .pick(
                        viewport,
                        &time,
                        true,
                        PickArea::Point(Point::new(7.5, 4.5)),
                        true
                    )?
                    .is_empty()
            );
            assert_eq!(
                {
                    let pose = scene
                        .editor_pose(viewport, &time, &[3], true, None)?
                        .unwrap();
                    pose.matrix.map_rect(pose.bounds).0
                },
                Rect::new(8., 2., 12., 6.)
            );
        }
        Ok(())
    }

    #[test]
    fn a_referenced_cameras_view_composes_inside_the_placement() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let child = folder.path().join("child.nothing");
        std::fs::write(
            &child,
            r##"<scene width="8" height="8" camera="close" background="#00FF00FF">
          <camera id="close" center-x="2" center-y="2" zoom="2"/>
          <shape><rect anchor-u="0" anchor-v="0" offset-x="2" offset-y="2" width="1" height="1"/>
            <fill><paint><solid color="#FF0000FF"/></paint></fill>
          </shape></scene>"##,
        )?;
        let master = Arc::new(NcfDocument::parse(folder.path().join("master.nothing"), r##"<scene width="20" height="12" frame-rate="24" background="#0000FFFF">
          <sequence href="child.nothing" begin="0f" dur="1f" source-start="0s" translate-x="6" translate-y="2"/>
        </scene>"##.to_owned())?);
        let scene = Scene::prepare(
            master,
            Arc::default(),
            &mut |path| NcfDocument::open(path).map(Arc::new),
            &mut |_| {},
        )?;
        let picture = scene.paint_frame(
            [20, 12],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        assert_eq!(pixel(&picture, 5, 2), [0, 0, 255, 255]);
        assert_eq!(pixel(&picture, 6, 2), [0, 255, 0, 255]);
        assert_eq!(pixel(&picture, 10, 6), [255, 0, 0, 255]);
        assert_eq!(pixel(&picture, 14, 2), [0, 0, 255, 255]);
        Ok(())
    }

    #[test]
    fn referenced_perspective_scene_resolves_the_cut_at_its_in_point() -> Result<()> {
        let folder = tempfile::tempdir()?;
        std::fs::write(
            folder.path().join("child.nothing"),
            r##"<scene width="16" height="8" frame-rate="24" camera="first" background="#00FF00FF">
              <animate attributeName="camera" fill="freeze">
                <key frame="0" value="first" ease="hold"/>
                <key frame="12" value="second"/>
              </animate>
              <camera id="first" projection="perspective" position-x="0" position-y="0" position-z="0"
                      focal-length-mm="36" sensor-width-mm="36"/>
              <camera id="second" projection="perspective" position-x="4" position-y="0" position-z="0"
                      focal-length-mm="36" sensor-width-mm="36"/>
              <plane translate-z="-16">
                <shape>
                  <rect width="4" height="4"/>
                  <fill><paint><solid color="#FF0000FF"/></paint></fill>
                </shape>
              </plane>
            </scene>"##,
        )?;
        let parent = NcfDocument::parse(
            folder.path().join("parent.nothing"),
            r##"<scene width="24" height="16" frame-rate="24" background="#0000FFFF">
              <sequence href="child.nothing" begin="0f" dur="1f" source-start="0.5s"
                        translate-x="4" translate-y="4"/>
            </scene>"##
                .to_owned(),
        )?;
        let scene = Scene::prepare(
            Arc::new(parent),
            Arc::default(),
            &mut |path| NcfDocument::open(path).map(Arc::new),
            &mut |_| {},
        )?;
        let picture = scene.paint_frame(
            [24, 16],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        assert!(pixel(&picture, 8, 8)[0] > 225);
        assert_eq!(pixel(&picture, 12, 8), [0, 255, 0, 255]);
        assert_eq!(pixel(&picture, 3, 4), [0, 0, 255, 255]);
        assert_eq!(pixel(&picture, 20, 4), [0, 0, 255, 255]);
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn each_scene_reference_resolves_assets_from_its_declaring_path() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("source.nothing");
        std::fs::write(
            &source,
            r#"<scene width="1" height="1" frame-rate="24">
            <sequence href="color.nothing" begin="0f" dur="1s" source-start="0s"/>
        </scene>"#,
        )?;
        for (name, color) in [("left", "#FF0000FF"), ("right", "#00FF00FF")] {
            let folder = dir.path().join(name);
            std::fs::create_dir(&folder)?;
            std::os::unix::fs::symlink(&source, folder.join("alias.nothing"))?;
            std::fs::write(
                folder.join("color.nothing"),
                format!(r#"<scene width="1" height="1" background="{color}"/>"#),
            )?;
        }
        let master = Arc::new(NcfDocument::parse(dir.path().join("master.nothing"), r#"<scene width="2" height="1" frame-rate="24">
            <sequence href="./left/alias.nothing" begin="0f" dur="1s" source-start="0s"/>
            <sequence href="./right/alias.nothing" begin="0f" dur="1s" source-start="0s" translate-x="1"/>
        </scene>"#.to_owned())?);
        let scene = Scene::prepare(
            master,
            Arc::default(),
            &mut |path| NcfDocument::open(path).map(Arc::new),
            &mut |_| {},
        )?;
        let raster = scene.paint_frame(
            [2, 1],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        assert_eq!(pixel(&raster, 0, 0), [255, 0, 0, 255]);
        assert_eq!(pixel(&raster, 1, 0), [0, 255, 0, 255]);
        Ok(())
    }

    #[test]
    fn backdrop_clamps_at_a_rotated_references_own_viewport() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let child = folder.path().join("window.nothing");
        std::fs::write(
            &child,
            r##"<scene width="24" height="20" background="#FFFFFF80">
              <shape><rect anchor-u="0" anchor-v="0" width="24" height="20"/>
                <backdrop-filter><blur sigma="4"/></backdrop-filter>
              </shape>
            </scene>"##,
        )?;
        let document = Arc::new(NcfDocument::parse(
            folder.path().join("master.nothing"),
            r#"<scene width="64" height="64" frame-rate="24">
              <sequence href="window.nothing" begin="0f" dur="1f" source-start="0s"
                        rotate="45" translate-x="30" translate-y="10"/>
            </scene>"#
                .to_owned(),
        )?);
        let scene = Scene::prepare(
            document,
            Arc::default(),
            &mut |path| NcfDocument::open(path).map(Arc::new),
            &mut |_| {},
        )?;
        let raster = scene.paint_frame(
            [64, 64],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        // A constant translucent plate stays constant, including pixels one
        // unit in from its scene edge after the placement rotates it.
        assert_eq!(pixel(&raster, 29, 13), [128; 4]);
        assert_eq!(pixel(&raster, 16, 10), [0; 4]);
        Ok(())
    }

    #[test]
    fn backdrop_kernel_follows_rotation_and_shear() -> Result<()> {
        let render = |transform| {
            source(&format!(
                r##"<scene width="64" height="64" background="#000000FF">
                  <shape><rect anchor-u="0" anchor-v="0" offset-x="30" offset-y="30" width="4" height="4"/>
                    <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                  </shape>
                  <shape pivot-x="32" pivot-y="32" {transform}>
                    <rect anchor-u="0" anchor-v="0" width="64" height="64"/>
                    <backdrop-filter><blur sigma="3"/></backdrop-filter>
                  </shape>
                </scene>"##,
            ))?
            .paint_frame(
                [64, 64],
                SampleTime::at(0, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::default(),
                None,
            )
        };
        let rotated = render(r#"scale-x="3" rotate="90""#)?;
        assert!(pixel(&rotated, 31, 39)[0] > 2 * pixel(&rotated, 39, 31)[0]);

        let sheared = render(r#"skew-x="45""#)?;
        assert!(pixel(&sheared, 36, 36)[0] > 2 * pixel(&sheared, 27, 36)[0]);
        Ok(())
    }

    #[test]
    fn compound_trim_preserves_pen_lifts_and_closing_joins() -> Result<()> {
        let scene = fixture("conformance/compound-trim.nothing", &[])?;
        for frame in [7, 0, 5, 6, 8, 6] {
            let raster = scene.paint_frame(
                [96, 64],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::default(),
                None,
            )?;
            for (x, y, covered) in [
                (8, 10, frame > 0),
                (56, 10, frame >= 6),
                (64, 10, false),
                (72, 10, frame > 6),
                (79, 10, frame > 6),
                (86, 10, frame == 8),
                (6, 28, frame >= 6),
                (72, 30, frame > 6),
                (38, 55, false),
                (47, 55, true),
                (57, 55, true),
                (64, 55, false),
                (70, 55, true),
                (81, 55, true),
                (86, 55, false),
            ] {
                assert_eq!(
                    pixel(&raster, x, y)[3],
                    if covered { 255 } else { 0 },
                    "frame {frame} at ({x}, {y})"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn trim_keeps_the_seam_join_only_for_a_complete_contour() -> Result<()> {
        for (path, start, end, probe, alpha) in [
            ("M8 10h16v4h-16z M40 10h40", "0", "0.4999999999", (6, 8), 0),
            ("M8 10h16v4h-16z M40 10h40", "0", "0.5", (6, 8), 255),
            ("M8 10h16v4h-16z", "0.4", "1.4", (25, 8), 255),
        ] {
            let raster = source(&format!(
                r##"<scene width="96" height="24"><shape>
              <path d="{path}"/><stroke stroke-width="6" stroke-linecap="butt">
              <trim start="{start}" end="{end}"/><paint><solid color="#FFFFFFFF"/></paint>
              </stroke></shape></scene>"##
            ))?
            .paint_frame(
                [96, 24],
                SampleTime::at(0, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::default(),
                None,
            )?;
            assert_eq!(pixel(&raster, probe.0, probe.1)[3], alpha, "{start}..{end}");
        }
        Ok(())
    }

    #[test]
    fn pass_through_opacity_covers_overlapping_strokes_once() -> Result<()> {
        let scene = source(
            r##"<scene width="72" height="48" background="#000000FF">
              <group translate-x="0.25" translate-y="0.25" opacity="0.5">
                <shape>
                  <path d="M8 16H32"/>
                  <stroke stroke-width="4" stroke-linecap="round">
                    <paint><solid color="#FFFFFFFF"/></paint>
                  </stroke>
                </shape>
                <shape>
                  <path d="M20 8V24"/>
                  <stroke stroke-width="4" stroke-linecap="round">
                    <paint><solid color="#FFFFFFFF"/></paint>
                  </stroke>
                </shape>
              </group>
            </scene>"##,
        )?;
        let raster = scene.paint_frame(
            [72, 48],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        for (x, y) in [(12, 16), (20, 16), (20, 10)] {
            let [r, g, b, a] = pixel(&raster, x, y);
            assert!(r.abs_diff(128) <= 1 && r == g && g == b && a == 255);
        }
        let [r, g, b, a] = pixel(&raster, 6, 16);
        assert!((1..127).contains(&r) && r == g && g == b && a == 255);
        assert_eq!(pixel(&raster, 5, 16), [0, 0, 0, 255]);
        assert_eq!(pixel(&raster, 56, 32), [0, 0, 0, 255]);
        Ok(())
    }

    #[test]
    fn compound_path_winding_controls_fill_mask_and_boolean() -> Result<()> {
        let scene = fixture("conformance/compound-path.nothing", &[])?;
        for frame in [1, 0, 1] {
            let raster = scene.paint_frame(
                [72, 24],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::default(),
                None,
            )?;
            for x in [0, 24, 48] {
                assert_eq!(pixel(&raster, x + 4, 12), [255; 4]);
                assert_eq!(
                    pixel(&raster, x + 12, 12),
                    if frame == 0 { [255; 4] } else { [0; 4] }
                );
            }
        }
        Ok(())
    }

    #[test]
    fn pass_through_source_filter_isolates_before_its_blur_animates() -> Result<()> {
        let scene = fixture("conformance/blending/source-filter.nothing", &[])?;
        for frame in [0, 1, 4, 0] {
            let raster = scene.paint_frame(
                [64, 32],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::default(),
                None,
            )?;
            if frame == 0 {
                assert_eq!(pixel(&raster, 16, 4), [0, 0, 0, 255]);
                assert_eq!(pixel(&raster, 48, 4), [255, 255, 0, 255]);
            }
            assert_eq!(pixel(&raster, 31, 0), [0, 0, 255, 255]);
            assert_eq!(pixel(&raster, 32, 0), [255; 4]);
            let [r, g, b, a] = pixel(&raster, 16, 20);
            assert!(
                r > 200 && r == g && b < 55 && a == 255,
                "{frame}: {r}, {g}, {b}, {a}"
            );
            let edge = pixel(&raster, 16, 13);
            if frame == 0 {
                assert_eq!(edge, [0, 0, 255, 255]);
            } else {
                assert!(edge[0] > 0 && edge[2] < 255, "{frame}: {edge:?}");
            }
        }
        Ok(())
    }

    #[test]
    fn source_filters_feed_forward_before_mask_and_opacity() -> Result<()> {
        let scene = source(
            r##"<scene width="96" height="44">
          <shape opacity="0.5">
            <rect anchor-u="0" anchor-v="0" offset-x="20" offset-y="16" width="12" height="12"/>
            <fill><paint><solid color="#55E0B8FF"/></paint></fill>
            <filter>
              <drop-shadow dx="18" color="#FF0000FF"/>
              <drop-shadow dx="24" color="#0000FFFF"/>
            </filter>
            <mask type="geometry"><shape><rect anchor-u="0" anchor-v="0" offset-x="44" offset-y="16" width="12" height="12"/></shape></mask>
          </shape>
        </scene>"##,
        )?;
        let raster = scene.paint_frame(
            [96, 44],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        for (x, color) in [(46, [1, 0, 0]), (54, [0, 0, 1])] {
            let [r, g, b, a] = pixel(&raster, x, 20);
            assert!(a.abs_diff(128) <= 1, "{x}: {a}");
            assert_eq!([r, g, b], color.map(|v| v * a));
        }
        for x in [25, 40, 66] {
            assert_eq!(pixel(&raster, x, 20), [0; 4]);
        }
        Ok(())
    }

    #[test]
    fn inner_shadow_preserves_translucent_alpha_and_tints_in_linear_srgb() -> Result<()> {
        let scene = source(
            r##"<scene width="40" height="24"><shape>
          <rect anchor-u="0" anchor-v="0" offset-x="4" offset-y="4" width="32" height="16"/>
          <fill><paint><solid color="#FFFFFF80"/></paint></fill>
          <filter><inner-shadow dx="6" color="#000000FF"/></filter>
        </shape></scene>"##,
        )?;
        let raster = scene.paint_frame(
            [40, 24],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        assert_eq!(pixel(&raster, 6, 12), [0, 0, 0, 128]);
        let [r, g, b, a] = pixel(&raster, 20, 12);
        assert_eq!([g, b, a], [r, r, 128]);
        assert!(r.abs_diff(94) <= 2, "linear sRGB result was {r}");
        assert_eq!(pixel(&raster, 37, 12), [0; 4]);
        Ok(())
    }

    #[test]
    fn rectangle_shadows_have_independent_casters_and_inset_coverage() -> Result<()> {
        let scene = source(
            r##"<scene width="96" height="44"><shape>
          <rect anchor-u="0" anchor-v="0" offset-x="20" offset-y="16" width="12" height="12"/>
          <box-shadow dx="18" color="#FF0000FF"/>
          <box-shadow dx="24" color="#0000FFFF"/>
          <box-shadow inset="true" spread="2" color="#00FF00FF"/>
        </shape></scene>"##,
        )?;
        let raster = scene.paint_frame(
            [96, 44],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        for (x, expected) in [
            (21, [0, 255, 0, 255]),
            (25, [0; 4]),
            (40, [255, 0, 0, 255]),
            (46, [0, 0, 255, 255]),
            (66, [0; 4]),
        ] {
            assert_eq!(pixel(&raster, x, 20), expected, "{x}");
        }
        Ok(())
    }

    #[test]
    fn blend_uses_the_assembled_paint_stack_within_its_drawable() -> Result<()> {
        let scene = source(
            r##"<scene width="64" height="48" background="#0000FFFF">
          <shape>
            <shape u="0" v="0" translate-x="-4">
              <rect anchor-u="0" anchor-v="0" width="14" height="12"/>
              <fill><paint><solid color="#00FF00FF"/></paint></fill>
            </shape>
            <rect anchor-u="0" anchor-v="0" offset-x="10" offset-y="10" width="20" height="12"/>
            <fill>
              <paint blend-mode="multiply"><solid color="#FF0000FF"/></paint>
              <paint><solid color="#FFFFFFFF"/></paint>
            </fill>
          </shape>
        </scene>"##,
        )?;
        let raster = scene.paint_frame(
            [64, 48],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        assert_eq!(pixel(&raster, 12, 15), [0, 255, 0, 255]);
        assert_eq!(pixel(&raster, 22, 15), [255; 4]);
        assert_eq!(pixel(&raster, 36, 15), [0, 0, 255, 255]);
        Ok(())
    }

    #[test]
    fn luminance_mask_multiplies_encoded_luminance_by_source_alpha() -> Result<()> {
        let scene = source(
            r##"<scene width="16" height="16"><shape>
          <rect anchor-u="0" anchor-v="0" width="16" height="16"/>
          <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
          <mask type="luminance"><shape>
            <rect anchor-u="0" anchor-v="0" offset-x="4" offset-y="4" width="8" height="8"/>
            <fill><paint><solid color="#00FF0080"/></paint></fill>
          </shape></mask>
        </shape></scene>"##,
        )?;
        let raster = scene.paint_frame(
            [16, 16],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        let [r, g, b, a] = pixel(&raster, 8, 8);
        assert!(a.abs_diff(92) <= 1, "{a}");
        assert_eq!([r, g, b], [a; 3]);
        assert_eq!(pixel(&raster, 1, 8), [0; 4]);
        Ok(())
    }

    #[test]
    fn nested_timed_image_uses_native_hold_boundaries_and_alpha() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let animation = dir.path().join("cut.gif");
        {
            let file = std::fs::File::create(animation)?;
            let mut gif = gif::Encoder::new(file, 2, 1, &[0, 0, 0, 255, 0, 0, 0, 255, 0])?;
            for (delay, row) in [(4, [1, 0]), (6, [0, 2])] {
                gif.write_frame(&gif::Frame {
                    delay,
                    width: 2,
                    height: 1,
                    transparent: Some(0),
                    dispose: gif::DisposalMethod::Background,
                    buffer: std::borrow::Cow::Borrowed(&row),
                    ..Default::default()
                })?;
            }
        }
        let scene = r#"<scene width="2" height="1" frame-rate="20">
          <sequence begin="1f" dur="0.05s" source-start="0.02s">
            <sequence href="cut.gif" begin="0f" dur="0.1s" source-start="0s"/>
          </sequence>
        </scene>"#;
        let doc = Arc::new(NcfDocument::parse(
            dir.path().join("cut.nothing"),
            scene.to_owned(),
        )?);
        let scene = Scene::prepare(doc, Arc::default(), &mut |_| unreachable!(), &mut |_| {})?;
        let reader = RefCell::default();
        let fps = FrameRate(100, 1);
        let clear = [0; 4];
        let red = [255, 0, 0, 255];
        let green = [0, 255, 0, 255];
        for (frame, expected) in [
            (10, [clear, clear]),
            (6, [red, clear]),
            (7, [clear, green]),
            (4, [clear, clear]),
            (5, [red, clear]),
            (9, [clear, green]),
        ] {
            let raster = scene.paint_frame(
                [2, 1],
                SampleTime::at(frame, None, 0),
                fps,
                true,
                &reader,
                None,
            )?;
            assert_eq!(
                [pixel(&raster, 0, 0), pixel(&raster, 1, 0)],
                expected,
                "frame {frame}"
            );
        }
        Ok(())
    }

    #[test]
    fn a_clip_between_pixels_has_the_soft_edge_of_a_still() -> Result<()> {
        let dir = tempfile::tempdir()?;
        {
            let file = std::fs::File::create(dir.path().join("clip.gif"))?;
            let mut gif = gif::Encoder::new(file, 4, 2, &[255, 0, 0, 0, 255, 0])?;
            for row in [[0; 8], [1; 8]] {
                gif.write_frame(&gif::Frame {
                    delay: 4,
                    width: 4,
                    height: 2,
                    buffer: std::borrow::Cow::Borrowed(&row),
                    ..Default::default()
                })?;
            }
        }
        let doc = Arc::new(NcfDocument::parse(
            dir.path().join("cut.nothing"),
            r##"<scene width="8" height="6" frame-rate="25">
          <sequence href="clip.gif" begin="0f" dur="1f" source-start="0s" translate-x="1.25"/>
          <shape translate-x="1.25" translate-y="3">
            <rect anchor-u="0" anchor-v="0" width="4" height="2"/>
            <fill><paint><solid color="#FF0000FF"/></paint></fill>
          </shape>
        </scene>"##
                .to_owned(),
        )?);
        let scene = Scene::prepare(doc, Arc::default(), &mut |_| unreachable!(), &mut |_| {})?;
        let raster = scene.paint_frame(
            [8, 6],
            SampleTime::at(0, None, 0),
            FrameRate(25, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        for (x, coverage) in [(0, 0_u8), (1, 191), (3, 255), (5, 64), (6, 0)] {
            for (y, source) in [(0, "footage"), (3, "still")] {
                let found = pixel(&raster, x, y);
                assert!(
                    found
                        .iter()
                        .zip([coverage, 0, 0, coverage])
                        .all(|(a, b)| a.abs_diff(b) <= 2),
                    "{source} at {x}: {found:?}, expected coverage {coverage}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn enlarged_footage_reads_between_pixels_like_a_still() -> Result<()> {
        // Red, clear, green. The clear pixel is blue underneath.
        let palette = [0, 0, 255, 255, 0, 0, 0, 255, 0];
        let dir = tempfile::tempdir()?;
        {
            let file = std::fs::File::create(dir.path().join("clip.gif"))?;
            let mut gif = gif::Encoder::new(file, 3, 1, &palette)?;
            for row in [[1, 0, 2], [2, 0, 1]] {
                gif.write_frame(&gif::Frame {
                    delay: 4,
                    width: 3,
                    height: 1,
                    transparent: Some(0),
                    dispose: gif::DisposalMethod::Background,
                    buffer: std::borrow::Cow::Borrowed(&row),
                    ..Default::default()
                })?;
            }
        }
        {
            let file = std::fs::File::create(dir.path().join("still.png"))?;
            let mut png = png::Encoder::new(file, 3, 1);
            png.set_color(png::ColorType::Rgba);
            png.write_header()?
                .write_image_data(&[255, 0, 0, 255, 0, 0, 255, 0, 0, 255, 0, 255])?;
        }
        let doc = Arc::new(NcfDocument::parse(
            dir.path().join("cut.nothing"),
            r#"<scene width="24" height="4" frame-rate="25">
          <sequence href="clip.gif" begin="0f" dur="1f" source-start="0s" scale-x="8" scale-y="2"/>
          <shape translate-y="2">
            <rect anchor-u="0" anchor-v="0" width="24" height="2"/>
            <fill><paint><image href="still.png"/></paint></fill>
          </shape>
        </scene>"#
                .to_owned(),
        )?);
        let scene = Scene::prepare(doc, Arc::default(), &mut |_| unreachable!(), &mut |_| {})?;
        let raster = scene.paint_frame(
            [24, 4],
            SampleTime::at(0, None, 0),
            FrameRate(25, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        for x in 0..24 {
            // Each source pixel is eight wide, with its center at 4, 12 and 20.
            let toward = (x as f32 + 0.5 - 12.) / 8.;
            let coverage = (255. * toward.abs().min(1.)).round() as u8;
            let expected = match toward < 0. {
                true => [coverage, 0, 0, coverage],
                false => [0, coverage, 0, coverage],
            };
            for (y, source) in [(1, "footage"), (3, "still")] {
                let found = pixel(&raster, x, y);
                assert!(
                    found.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 1),
                    "{source} at {x}: {found:?}, expected {expected:?}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn webp_placement_uses_native_size_and_preserves_disposal_alpha() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/images/webp/patches.generated.webp");
        std::fs::copy(fixture, dir.path().join("clip.webp"))?;
        let doc = Arc::new(NcfDocument::parse(dir.path().join("cut.nothing"), r#"<scene width="8" height="4" frame-rate="25">
          <sequence href="clip.webp" begin="0f" dur="0.1s" source-start="0.02s" translate-x="2" translate-y="1"/>
        </scene>"#.to_owned())?);
        let scene = Scene::prepare(doc, Arc::default(), &mut |_| unreachable!(), &mut |_| {})?;
        let reader = RefCell::default();
        let clear = [0; 4];
        for (frame, expected) in [
            (1, [clear, [0, 255, 0, 255]]),
            (0, [[255, 0, 0, 255], clear]),
            (5, [clear, clear]),
        ] {
            let raster = scene.paint_frame(
                [8, 4],
                SampleTime::at(frame, None, 0),
                FrameRate(50, 1),
                true,
                &reader,
                None,
            )?;
            assert_eq!(
                [pixel(&raster, 2, 1), pixel(&raster, 5, 1)],
                expected,
                "frame {frame}"
            );
            assert_eq!(pixel(&raster, 1, 1), clear);
            assert_eq!(pixel(&raster, 6, 1), clear);
        }
        Ok(())
    }

    #[test]
    fn movie_placement_reads_relative_vfr_presentation_time() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/video/numbered-vfr.generated.mp4");
        std::fs::copy(fixture, dir.path().join("clip.mp4"))?;
        let doc = Arc::new(NcfDocument::parse(
            dir.path().join("cut.nothing"),
            r#"<scene width="640" height="360" frame-rate="24">
          <sequence href="clip.mp4" begin="1/60s" dur="1/6s" source-start="1/5s"/>
        </scene>"#
                .to_owned(),
        )?);
        let scene = Scene::prepare(doc, Arc::default(), &mut |_| unreachable!(), &mut |_| {})?;
        let reader = RefCell::default();
        for (frame, expected) in [
            (5, Some(7)),
            (4, Some(6)),
            (0, None),
            (1, Some(6)),
            (5, Some(7)),
            (11, None),
        ] {
            let raster = scene.paint_frame(
                [640, 360],
                SampleTime::at(frame, None, 0),
                FrameRate(60, 1),
                true,
                &reader,
                None,
            )?;
            let observed = (pixel(&raster, 16, 344)[3] != 0).then(|| {
                (0..7).fold(0, |number, bit| {
                    number | (u32::from(pixel(&raster, 16 + 16 * bit, 344)[0] > 128) << bit)
                })
            });
            assert_eq!(observed, expected, "frame {frame}");
        }
        Ok(())
    }

    #[cfg(all(feature = "host-audio", unix))]
    #[test]
    fn timeline_edit_reuses_movie_indexes_until_the_source_or_profile_changes() -> Result<()> {
        use crate::{
            AuthoringDocument, graphics::PreparedRasterAssets, project::Drafts,
            project_watch::ProjectInputs,
        };
        use std::fs;

        fn nested_movie(document: &AuthoringDocument) -> &Arc<media::Picture> {
            document
                .project
                .graphic_scopes()
                .flatten()
                .find_map(|layer| match &layer.content {
                    Content::Ncf { scene, .. } => scene.media.values().next(),
                    _ => None,
                })
                .expect("movie inside the placed scene")
        }

        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/video/numbered-vfr.generated.mp4");
        let movie = root.join("clip.mp4");
        let scene = root.join("cut.nothing");
        let index = root.join("composition.timeline");
        let composition =
            "composition fps 24/1 size 640x360\n[0,24) V1 clip.mp4\n[2,10) V2 cut.nothing\n";
        let artwork = r#"<scene width="640" height="360" frame-rate="24">
          <sequence href="clip.mp4" begin="0f" dur="8f" source-start="0s"/>
        </scene>"#;
        fs::copy(&fixture, &movie)?;
        fs::write(&index, composition)?;
        fs::write(&scene, artwork)?;
        let (initial, initial_inputs) = ProjectInputs::load(root)?;
        let initial_rasters =
            PreparedRasterAssets::prepare(&initial.project, None, &initial_inputs)?;
        let direct = (movie.clone(), [640, 360]);

        let moved = composition.replace("[2,10)", "[4,12)");
        let mut draft = Drafts::from([(index.clone(), moved.clone().into_bytes().into())]);
        let (edit, edit_inputs) =
            ProjectInputs::load_candidate(root, Some(&draft), Some(&initial))?;
        let edit_rasters = PreparedRasterAssets::prepare(
            &edit.project,
            Some((&initial_rasters, &initial_inputs)),
            &edit_inputs,
        )?;
        assert!(Arc::ptr_eq(nested_movie(&initial), nested_movie(&edit)));
        assert!(Arc::ptr_eq(
            &initial_rasters.profiles[&direct],
            &edit_rasters.profiles[&direct]
        ));

        let changed_rate = moved.replace("24/1", "30/1");
        draft.insert(index.clone(), changed_rate.into_bytes().into());
        let (faster, faster_inputs) =
            ProjectInputs::load_candidate(root, Some(&draft), Some(&edit))?;
        let faster_rasters = PreparedRasterAssets::prepare(
            &faster.project,
            Some((&edit_rasters, &edit_inputs)),
            &faster_inputs,
        )?;
        assert!(Arc::ptr_eq(nested_movie(&edit), nested_movie(&faster)));
        assert!(!Arc::ptr_eq(
            &edit_rasters.profiles[&direct],
            &faster_rasters.profiles[&direct]
        ));

        draft.insert(index.clone(), moved.into_bytes().into());
        draft.insert(
            scene.clone(),
            artwork.replace("8f", "50s").into_bytes().into(),
        );
        let error = ProjectInputs::load_candidate(root, Some(&draft), Some(&edit))
            .err()
            .expect("reused index must still validate the requested source interval");
        assert!(format!("{error:#}").contains("source interval"));
        draft.remove(&scene);

        let replacement = root.join("new.mp4");
        fs::copy(&fixture, &replacement)?;
        fs::rename(replacement, &movie)?;
        let (replaced, replaced_inputs) =
            ProjectInputs::load_candidate(root, Some(&draft), Some(&edit))?;
        let replaced_rasters = PreparedRasterAssets::prepare(
            &replaced.project,
            Some((&edit_rasters, &edit_inputs)),
            &replaced_inputs,
        )?;
        assert!(!Arc::ptr_eq(nested_movie(&edit), nested_movie(&replaced)));
        assert!(!Arc::ptr_eq(
            &edit_rasters.profiles[&direct],
            &replaced_rasters.profiles[&direct]
        ));
        Ok(())
    }

    #[cfg(feature = "host-audio")]
    #[test]
    fn an_unpainted_backdrop_shape_is_pickable_when_its_blur_is_active() -> Result<()> {
        let scene = source(
            r##"<scene width="48" height="40" frame-rate="24">
          <shape><rect anchor-u="0" anchor-v="0" width="48" height="16"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape>
          <shape translate-x="5">
            <rect anchor-u="0" anchor-v="0" offset-x="4" offset-y="4" width="20" height="20"/>
            <backdrop-filter><blur>
              <animate attributeName="sigma" fill="freeze">
                <key frame="0" value="0" ease="hold"/><key frame="1" value="2"/>
              </animate>
            </blur></backdrop-filter>
            <mask type="geometry"><shape><rect anchor-u="0" anchor-v="0" offset-x="8" offset-y="8" width="8" height="8"/></shape></mask>
          </shape>
        </scene>"##,
        )?;
        let seek = |frame, area, front_only| {
            scene.pick(
                [48, 40],
                &ncf::frame_time(frame, 24, 1),
                true,
                area,
                front_only,
            )
        };
        let inside = PickArea::Point(Point::new(16., 15.));
        assert_eq!(seek(0, inside.clone(), true)?, vec![vec![0]]);
        assert_eq!(seek(1, inside, true)?, vec![vec![1]]);
        let outside_mask = PickArea::Point(Point::new(10., 15.));
        assert_eq!(seek(1, outside_mask, true)?, vec![vec![0]]);
        let region = SkPath::rect(Rect::new(15., 14., 17., 16.), None);
        assert_eq!(
            seek(1, PickArea::Region(region), false)?,
            [vec![1], vec![0]]
        );
        Ok(())
    }

    #[cfg(feature = "host-audio")]
    #[test]
    fn linked_movie_picking_follows_placement_time_transform_and_mask() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/video/numbered-vfr.generated.mp4");
        std::fs::copy(fixture, dir.path().join("clip.mp4"))?;
        let document = Arc::new(NcfDocument::parse(
            dir.path().join("cut.nothing"),
            r##"<scene width="48" height="40" frame-rate="24">
          <shape><rect anchor-u="0" anchor-v="0" width="48" height="40"/><fill><paint><solid color="#FF0000FF"/></paint></fill></shape>
          <sequence href="clip.mp4" begin="1f" dur="2f" source-start="0s" translate-x="4" translate-y="3">
            <mask type="geometry"><shape><rect anchor-u="0" anchor-v="0" offset-x="3" offset-y="4" width="10" height="8"/></shape></mask>
          </sequence>
        </scene>"##
                .to_owned(),
        )?);
        let scene = Scene::prepare(
            document,
            Arc::default(),
            &mut |_| unreachable!(),
            &mut |_| {},
        )?;
        let seek = |frame, area, front_only| {
            scene.pick(
                [48, 40],
                &ncf::frame_time(frame, 24, 1),
                true,
                area,
                front_only,
            )
        };
        let covered = Point::new(10., 10.);
        for (frame, point, front) in [
            (0, covered, 0),
            (1, covered, 1),
            (2, covered, 1),
            (3, covered, 0),
            (1, Point::new(5., 10.), 0),
        ] {
            assert_eq!(
                seek(frame, PickArea::Point(point), true)?,
                vec![vec![front]],
                "frame {frame}, {point:?}",
            );
        }
        let region = SkPath::rect(Rect::new(8., 7., 11., 11.), None);
        assert_eq!(
            seek(1, PickArea::Region(region), false)?,
            [vec![1], vec![0]]
        );
        Ok(())
    }

    #[test]
    fn a_movies_soundtrack_requires_an_explicit_unanimated_mute() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/video/numbered-vfr.generated.mp4");
        let output = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-i"])
            .arg(fixture)
            .args([
                "-f",
                "lavfi",
                "-i",
                "anullsrc=channel_layout=stereo:sample_rate=48000",
                "-map",
                "0:v",
                "-map",
                "1:a",
                "-c:v",
                "copy",
                "-c:a",
                "aac",
                "-shortest",
            ])
            .arg(dir.path().join("clip.mp4"))
            .output()?;
        ensure!(
            output.status.success(),
            "ffmpeg: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let prepare = |second: &str| -> Result<Scene> {
            let doc = Arc::new(NcfDocument::parse(
                dir.path().join("cut.nothing"),
                format!(
                    r#"<scene width="640" height="360" frame-rate="24">
                <sequence href="clip.mp4" begin="0f" dur="1f" source-start="0s" gain="0"/>{second}
            </scene>"#
                ),
            )?);
            Scene::prepare(doc, Arc::default(), &mut |_| unreachable!(), &mut |_| {})
        };
        let scene = prepare("")?;
        let raster = scene.paint_frame(
            [640, 360],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        assert_eq!(pixel(&raster, 0, 0)[3], 255);
        for second in [
            r#"<sequence href="clip.mp4" begin="1f" dur="1f" source-start="0s"/>"#,
            r#"<sequence href="clip.mp4" begin="1f" dur="1f" source-start="0s" gain="0"><animate attributeName="gain"><key frame="0" value="0" ease="linear"/><key frame="1" value="1"/></animate></sequence>"#,
            r#"<group><morph id="unmute" weight="1"/><sequence href="clip.mp4" begin="1f" dur="1f" source-start="0s" gain="0"><morph-target morph="unmute" gain="1"/></sequence></group>"#,
        ] {
            let error = format!("{:#}", prepare(second).unwrap_err());
            assert!(error.contains("static gain of zero"), "{error}");
        }
        Ok(())
    }

    #[test]
    fn canonical_rectangle_and_editable_cutout_match_upstream_probes() -> Result<()> {
        let fps = FrameRate(24, 1);
        let time = SampleTime::at(0, None, 0);
        let rectangle = fixture("conformance/rectangle.nothing", &[])?;
        let raster = rectangle.paint_frame([64, 64], time, fps, true, &RefCell::default(), None)?;
        assert_eq!(pixel(&raster, 12, 12), [0xCD, 0x68, 0x43, 0xFF]);
        assert_eq!(pixel(&raster, 4, 4), [0; 4]);
        assert_eq!(pixel(&raster, 50, 20), [0; 4]);

        let font = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/fonts/PT_Serif/PTSerif-Bold.ttf");
        let cutout = fixture("conformance/cutout.nothing", &[("PT Serif", 700, &font)])?;
        let raster = cutout.paint_frame([304, 64], time, fps, true, &RefCell::default(), None)?;
        assert_eq!(pixel(&raster, 16, 32), [51, 102, 255, 255]);
        assert_eq!(pixel(&raster, 48, 32), [0; 4]);
        for x in [148, 175, 209, 229, 243] {
            assert_eq!(pixel(&raster, x, 30), [0; 4], "{x}");
        }
        for x in [156, 185, 202, 219] {
            assert_eq!(pixel(&raster, x, 24), [41, 84, 126, 255], "{x}");
        }
        assert!((113..296).all(|x| pixel(&raster, x, 36) == [255; 4]));
        Ok(())
    }

    #[test]
    fn compact_svg_flags_and_trim_match_upstream_probes() -> Result<()> {
        let scene = fixture("examples/path-syntax.nothing", &[])?;
        for (frame, expected) in [
            (0, [0, 0, 0]),
            (12, [255, 255, 0]),
            (24, [255, 255, 255]),
            (12, [255, 255, 0]),
        ] {
            let raster = scene.paint_frame(
                [120, 92],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::default(),
                None,
            )?;
            let observed = [(31, 64), (51, 56), (88, 64)].map(|(x, y)| pixel(&raster, x, y)[3]);
            assert_eq!(observed, expected, "frame {frame}");
        }
        Ok(())
    }

    #[test]
    fn path_morph_paints_and_moves_its_vertex_attachment() -> Result<()> {
        let scene = source(
            r##"<scene width="36" height="36" frame-rate="24">
                <shape>
                    <path d="M4 4 H28 V12 H4 Z">
                        <animate attributeName="d" fill="freeze">
                            <key frame="0" value="M4 4 H28 V12 H4 Z" ease="linear"/>
                            <key frame="8" value="M4 4 H28 V28 H4 Z"/>
                        </animate>
                    </path>
                    <fill><paint><solid color="#0080FFFF"/></paint></fill>
                    <shape vertex="2">
                        <circle r="2"/>
                        <fill><paint><solid color="#FF0000FF"/></paint></fill>
                    </shape>
                </shape>
            </scene>"##,
        )?;
        let reader = RefCell::default();
        for (frame, bottom) in [(0, 12), (4, 20), (8, 28), (4, 20), (0, 12)] {
            let raster = scene.paint_frame(
                [36, 36],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &reader,
                None,
            )?;
            for (x, y, expected) in [
                (10, bottom - 1, [0, 128, 255, 255]),
                (10, bottom, [0; 4]),
                (28, bottom - 3, [0; 4]),
                (28, bottom, [255, 0, 0, 255]),
                (28, bottom + 3, [0; 4]),
            ] {
                assert_eq!(
                    pixel(&raster, x, y),
                    expected,
                    "frame {frame} at ({x}, {y})"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn compound_trim_checks_base_and_unsampled_keys_at_their_source() -> Result<()> {
        for (path, end, keys, invalid) in [
            (
                "M 1 1 H 7 Z M 12 1 H 18 Z",
                "1.1",
                "",
                "<trim>: invalid end",
            ),
            ("M 0 0 M 1 1 H 7 Z", "1.1", "", "<trim>: invalid end"),
            ("M 1 1 H 7 Z Z", "1.1", "", "<trim>: invalid end"),
            (
                "M 1 1 H 7 Z M 12 1 H 18 Z",
                "1",
                r#"<animate attributeName="end">
                    <key frame="12" value="0.5" ease="hold"/>
                    <key frame="24" value="-0.1"/>
                </animate>"#,
                "<key>: invalid end",
            ),
        ] {
            let scene = source(&format!(
                r##"<scene width="24" height="16" frame-rate="24">
                    <shape><path d="{path}"/>
                        <stroke stroke-width="0">
                            <trim start="0" end="{end}">{keys}</trim>
                            <paint><solid color="#FFFFFFFF"/></paint>
                        </stroke>
                    </shape>
                </scene>"##
            ))?;
            let result = scene.paint_frame(
                [24, 16],
                SampleTime::at(0, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::default(),
                None,
            );
            let error = result
                .err()
                .context("expected an invalid trim diagnostic")?;
            assert!(format!("{error:#}").contains(invalid), "{error:#}");
        }
        Ok(())
    }

    #[test]
    fn attachment_follows_the_same_contour_as_its_stroke_trim() -> Result<()> {
        let scene = fixture("conformance/attached-drawables/01-road-arrow.nothing", &[])?;
        let yellow = [255, 194, 61, 255];
        for (frame, x, y) in [(0, 16, 16), (12, 66, 16), (18, 76, 31), (24, 76, 56)] {
            let raster = scene.paint_frame(
                [128, 96],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::default(),
                None,
            )?;
            assert_eq!(pixel(&raster, x, y), yellow, "frame {frame}");
        }
        Ok(())
    }

    #[test]
    fn attachment_turns_at_the_exact_trim_corner() -> Result<()> {
        let scene = source(
            r##"<scene width="80" height="64" frame-rate="24">
              <shape>
                <polyline points="10,10 63,10 63,57"/>
                <stroke stroke-width="2">
                  <trim start="0" end="0">
                    <animate attributeName="end" fill="freeze">
                      <key frame="0" value="0" ease="linear"/>
                      <key frame="100" value="1"/>
                    </animate>
                  </trim>
                  <paint><solid color="#0000FFFF"/></paint>
                </stroke>
                <group along="0" orient="auto">
                  <animate attributeName="along" fill="freeze">
                    <key frame="0" value="0" ease="linear"/>
                    <key frame="100" value="1"/>
                  </animate>
                  <shape>
                    <rect width="14" height="6" offset-x="7"/>
                    <fill><paint><solid color="#FF0000FF"/></paint></fill>
                  </shape>
                </group>
              </shape>
            </scene>"##,
        )?;
        // One unit per frame. The preceding f32 distance is 53 - 2^-18.
        let before = SampleTime::at(52, None, 0).with_fraction(Some((262_143, 262_144)));
        let corner = SampleTime::at(53, None, 0);
        for (time, right, down) in [(before, RED, [0; 4]), (corner, [0; 4], RED)] {
            let raster = scene.paint_frame(
                [80, 64],
                time,
                FrameRate(24, 1),
                true,
                &RefCell::default(),
                None,
            )?;
            assert_eq!(pixel(&raster, 56, 10), BLUE);
            assert_eq!(pixel(&raster, 70, 10), right, "frame {}", time.frame);
            assert_eq!(pixel(&raster, 63, 17), down, "frame {}", time.frame);
        }
        Ok(())
    }

    #[test]
    fn attachment_keeps_its_origin_before_a_closed_contour_seam() -> Result<()> {
        // The final 1/32 lap is eight units on this square. Narrowing the
        // unwrapped locator first would round it up to the seam at (10, 10).
        let scene = source(
            r##"<scene width="84" height="84" frame-rate="24">
              <shape>
                <polygon points="10,10 74,10 74,74 10,74"/>
                <shape along="1048576.96875">
                  <rect width="4" height="4"/>
                  <fill><paint><solid color="#FF0000FF"/></paint></fill>
                </shape>
              </shape>
            </scene>"##,
        )?;
        let raster = scene.paint_frame(
            [84, 84],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        assert_eq!(pixel(&raster, 10, 18), RED);
        assert_eq!(pixel(&raster, 10, 10), [0; 4]);
        Ok(())
    }

    #[test]
    fn attachment_vertices_follow_authored_curve_stretches() -> Result<()> {
        let scene = fixture("conformance/attached-drawables/12-vertices.nothing", &[])?;
        let raster = scene.paint_frame(
            [640, 360],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        assert_eq!(pixel(&raster, 140, 40), [255, 194, 61, 255]);
        assert_eq!(pixel(&raster, 140, 65), [90, 209, 166, 255]);
        assert_eq!(pixel(&raster, 490, 125), [90, 209, 166, 255]);
        assert_eq!(pixel(&raster, 300, 160), [255, 194, 61, 255]);
        Ok(())
    }

    // Match the innermost source location, ignoring tags mentioned in the
    // explanation or in earlier contexts from the parent drawable.
    fn brush_diagnostic_matches(
        path: &Path,
        doc: &roxmltree::Document<'_>,
        error: &str,
        want: &str,
    ) -> bool {
        let Some((tag, hint)) = want.strip_prefix("diag ").and_then(|s| s.split_once(' ')) else {
            return false;
        };
        doc.descendants()
            .filter(|node| node.is_element())
            .filter_map(|node| {
                let loc = ncf::location(path, node);
                error
                    .rfind(&loc)
                    .map(|at| (at, loc.len(), node.tag_name().name()))
            })
            .max_by_key(|(at, _, _)| *at)
            .is_some_and(|(at, len, owner)| {
                tag == format!("<{owner}>") && !hint.is_empty() && error[at + len..].contains(hint)
            })
    }

    #[test]
    fn brush_diagnostics_reject_the_wrong_owner_even_when_mentioned() -> Result<()> {
        let path = Path::new("sample.nothing");
        let doc = roxmltree::Document::parse("<stroke><brush/></stroke>")?;
        let stroke = ncf::location(path, doc.root_element());
        let brush = ncf::location(path, doc.root_element().first_element_child().unwrap());
        let message = format!("{stroke}: {brush}: missing artwork on <stroke>");
        assert!(brush_diagnostic_matches(
            path,
            &doc,
            &message,
            "diag <brush> missing artwork"
        ));
        assert!(!brush_diagnostic_matches(
            path,
            &doc,
            &message,
            "diag <stroke> missing artwork"
        ));
        Ok(())
    }

    /// Run every observation of the brush cases in one folder of the shared
    /// corpus and count them. Each is read from whole pixels at one unit per
    /// pixel. An observation holds over a disc of radius 1.5, which contains
    /// the pixel under its point.
    fn brush_cases(folder: &str) -> Result<usize> {
        brush_cases_with(folder, None)
    }

    fn brush_cases_with(
        folder: &str,
        mut gpu: Option<&mut crate::render::gpu::Gpu>,
    ) -> Result<usize> {
        fn copy(from: &Path, to: &Path) -> Result<()> {
            std::fs::create_dir_all(to)?;
            for entry in std::fs::read_dir(from)? {
                let entry = entry?;
                let target = to.join(entry.file_name());
                if entry.file_type()?.is_dir() {
                    copy(&entry.path(), &target)?;
                } else {
                    std::fs::copy(entry.path(), target)?;
                }
            }
            Ok(())
        }
        let corpus =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ncf/conformance/brush-strokes");
        // An edited scene still sits beside its artwork.
        let scratch = tempfile::tempdir()?;
        copy(&corpus, scratch.path())?;
        let cases = corpus.join(folder);
        let mut names: Vec<String> = std::fs::read_dir(&cases)?
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                (path.extension()? == "expect")
                    .then(|| path.file_stem()?.to_str().map(str::to_owned))?
            })
            .collect();
        names.sort();
        ensure!(!names.is_empty(), "no brush cases in {}", cases.display());

        let mut checked = 0;
        for name in names {
            let original = std::fs::read_to_string(cases.join(format!("{name}.nothing")))?;
            let expectations = std::fs::read_to_string(cases.join(format!("{name}.expect")))?;
            // Each edit applies to the scene as written.
            let mut variants = vec![(original.clone(), Vec::new())];
            for line in expectations.lines().map(str::trim) {
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                if let Some(edit) = line.strip_prefix("edit: ") {
                    let (old, new) = edit.split_once(" -> ").context("edit: old -> new")?;
                    ensure!(original.matches(old).count() == 1, "{name}: {line}");
                    variants.push((original.replacen(old, new, 1), Vec::new()));
                    continue;
                }
                let (frame, observation) = line
                    .strip_prefix("frame ")
                    .and_then(|rest| rest.split_once(": "))
                    .with_context(|| format!("{name}: {line}"))?;
                let frame: u32 = frame.parse()?;
                variants.last_mut().unwrap().1.push((frame, observation));
            }

            for (source, observations) in variants {
                let path = scratch.path().join(folder).join(format!("{name}.nothing"));
                std::fs::write(&path, &source)?;
                let xml = roxmltree::Document::parse(&source);
                let size = xml.as_ref().ok().and_then(|xml| {
                    let read = |key| {
                        xml.root_element()
                            .unqualified_attribute(key)?
                            .parse::<u32>()
                            .ok()
                    };
                    Some([read("width")?, read("height")?])
                });
                let scene = NcfDocument::open(&path).and_then(|document| {
                    Scene::prepare(
                        Arc::new(document),
                        Arc::default(),
                        &mut |path| NcfDocument::open(path).map(Arc::new),
                        &mut |_| {},
                    )
                });
                let mut frames: Vec<u32> = observations.iter().map(|(frame, _)| *frame).collect();
                frames.sort_unstable();
                frames.dedup();
                for frame in frames {
                    let wanted: Vec<&str> = observations
                        .iter()
                        .filter(|(at, _)| *at == frame)
                        .map(|(_, observation)| *observation)
                        .collect();
                    let picture = scene
                        .as_ref()
                        .map_err(|error| format!("{error:#}"))
                        .and_then(|scene| {
                            let size = size.context("canvas size").map_err(|e| e.to_string())?;
                            if let Some(gpu) = gpu.as_deref_mut() {
                                // Inspect the raw texture before composition over a
                                // background, with the same premultiplication as CPU.
                                let (texture, origin) = scene
                                    .paint_frame_on(
                                        gpu.skia_for_test(),
                                        size.into(),
                                        SampleTime::at(frame, None, 0),
                                        FrameRate(24, 1),
                                        true,
                                        &RefCell::default(),
                                        None,
                                        None,
                                    )
                                    .map_err(|error| format!("{error:#}"))?;
                                let rgba = gpu
                                    .read_texture(&texture)
                                    .map_err(|error| format!("{error:#}"))?;
                                return Ok(Raster { size, origin, rgba });
                            }
                            scene
                                .paint_frame(
                                    size,
                                    SampleTime::at(frame, None, 0),
                                    FrameRate(24, 1),
                                    true,
                                    &RefCell::default(),
                                    None,
                                )
                                .map_err(|error| format!("{error:#}"))
                        });
                    let refused = wanted.iter().any(|want| want.starts_with("diag "));
                    let raster = match picture {
                        Err(error) if refused => {
                            // A refused sample has no picture to observe.
                            ensure!(
                                wanted.iter().all(|want| want.starts_with("diag ")),
                                "{name} frame {frame}"
                            );
                            let doc = xml.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?;
                            for want in &wanted {
                                ensure!(
                                    brush_diagnostic_matches(&path, doc, &error, want),
                                    "{name} frame {frame}: {want}; got {error}"
                                );
                            }
                            checked += wanted.len();
                            continue;
                        }
                        Err(error) => bail!("{name} frame {frame}: {error}"),
                        Ok(_) if refused => {
                            bail!("{name} frame {frame}: expected a diagnostic: {wanted:?}")
                        }
                        Ok(raster) => raster,
                    };
                    for want in wanted {
                        let fields: Vec<&str> = want.split_whitespace().collect();
                        let (x, y): (f64, f64) = (fields[1].parse()?, fields[2].parse()?);
                        let [r, g, b, a] = pixel(&raster, x.floor() as usize, y.floor() as usize);
                        let at = format!("{name} frame {frame}: {want}; got {:?}", [r, g, b, a]);
                        match (fields[0], fields.get(3)) {
                            ("clear", None) => ensure!(a == 0, "{at}"),
                            // No paint in these cases is under half opaque.
                            ("ink", None) => ensure!(a >= 126, "{at}"),
                            ("ink", Some(color)) => {
                                let value = u32::from_str_radix(
                                    color.strip_prefix('#').context("color")?,
                                    16,
                                )?
                                .to_be_bytes();
                                // The topmost paint over a clear canvas, with
                                // premultiplied alpha.
                                let alpha = u32::from(value[3]);
                                for (got, straight) in [r, g, b].into_iter().zip(value) {
                                    let want = (u32::from(straight) * alpha + 127) / 255;
                                    ensure!(u32::from(got).abs_diff(want) <= 2, "{at}");
                                }
                                ensure!(u32::from(a).abs_diff(alpha) <= 2, "{at}");
                            }
                            _ => bail!("{name}: unknown expectation: {want}"),
                        }
                        checked += 1;
                    }
                }
            }
        }
        Ok(checked)
    }

    #[test]
    fn brushed_strokes_meet_the_shared_cases() -> Result<()> {
        let checked = brush_cases("")?;
        ensure!(checked == 485, "{checked} expectations ran, not 485");
        Ok(())
    }

    #[cfg(all(target_os = "macos", feature = "skia-gpu"))]
    #[test]
    fn gpu_brush_shared_cases() -> Result<()> {
        use crate::{RenderBackend, RenderPainter};
        let mut gpu =
            crate::render::gpu::Gpu::new_for_backend(RenderBackend::Metal, RenderPainter::Gpu)?;
        for folder in ["", "tonal", "profile", "slice", "loop", "masked"] {
            brush_cases_with(folder, Some(&mut gpu))?;
        }
        Ok(())
    }

    #[test]
    fn brush_precision_tracks_device_magnification() -> Result<()> {
        // An original CC0 cubic, drawn directly and inside an inversely
        // scaled group. Powers of two leave the coordinates exactly equal.
        let cases =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ncf/conformance/brush-strokes");
        let scratch = tempfile::tempdir()?;
        for art in ["assets/box.svg", "tonal/assets/full.png"] {
            let file = cases.join(art);
            let name = file.file_name().unwrap().to_str().unwrap();
            std::fs::copy(&file, scratch.path().join(name))?;
            let draw = |scale: f32| -> Result<Raster> {
                let [x, y, a, b, c, d, u, v, w] =
                    [45., 226., 131., -240., 469., 600., 555., 75., 48.].map(|n| n / scale);
                let scene = format!(
                    r##"<scene width="600" height="348" frame-rate="24">
                    <group scale-x="{scale}" scale-y="{scale}"><shape>
                      <path d="M{x} {y}C{a} {b} {c} {d} {u} {v}"/>
                      <stroke stroke-width="{w}"><brush type="stretch" href="./{name}"/>
                      <paint><solid color="#000000FF"/></paint></stroke>
                    </shape></group></scene>"##
                );
                let path = scratch.path().join("scaled.nothing");
                std::fs::write(&path, scene)?;
                Scene::prepare(
                    Arc::new(NcfDocument::open(&path)?),
                    Arc::default(),
                    &mut |path| NcfDocument::open(path).map(Arc::new),
                    &mut |_| {},
                )?
                .paint_frame(
                    [600, 348],
                    SampleTime::at(0, None, 0),
                    FrameRate(24, 1),
                    true,
                    &RefCell::default(),
                    None,
                )
            };
            let native = draw(1.)?;
            assert!(native.rgba.chunks_exact(4).any(|pixel| pixel[3] == 255));
            for scale in [8., 32., 128., 512.] {
                let scaled = draw(scale)?;
                assert!(native.rgba == scaled.rgba, "{art} at {scale}x");
            }
        }
        Ok(())
    }

    #[test]
    fn hidden_rig_samples_referenced_brushes_without_drawing_stretch_masks() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/brush-strokes/outer.nothing");
        let outer = r##"<scene width="8" height="8" frame-rate="24" background="#FFFFFFFF">
            <group id="gate" opacity="0">
              <animate attributeName="opacity" fill="freeze">
                <key frame="0" value="0" ease="hold"/><key frame="1" value="1"/>
              </animate>
              <sequence href="child.nothing" begin="0f" dur="2f" source-start="0s"/>
            </group>
        </scene>"##;
        let child = r##"<scene width="8" height="8">
            <shape><line x1="0" y1="4" x2="8" y2="4"/>
              <stroke stroke-width="4">
                <brush type="stretch" href="./tonal/assets/even.png"/>
                <paint><solid color="#FF0000FF"/></paint>
              </stroke>
            </shape>
        </scene>"##;
        let load = |child: &str| -> Result<Scene> {
            Scene::prepare(
                Arc::new(NcfDocument::parse(&path, outer.to_owned())?),
                Arc::default(),
                &mut |path| NcfDocument::parse(path, child.to_owned()).map(Arc::new),
                &mut |_| {},
            )
        };
        let stacked = child.replace(
            "</stroke>",
            r##"<paint blend-mode="screen"><solid color="#0000FFFF"/></paint></stroke>"##,
        );
        for (xml, visible) in [
            (child, [255, 127, 127, 255]),
            (stacked.as_str(), [255, 127, 255, 255]),
        ] {
            let scene = load(xml)?;
            brush::STRETCH_MASKS.set(0);
            paint::TONAL_LAYERS.set(0);
            assert_eq!(center_pixel(&scene, 0)?, [255; 4]);
            assert_eq!(brush::STRETCH_MASKS.get(), 0);
            assert_eq!(paint::TONAL_LAYERS.get(), 0);
            assert_eq!(center_pixel(&scene, 1)?, visible);
            assert_eq!(brush::STRETCH_MASKS.get(), 1);
            assert_eq!(paint::TONAL_LAYERS.get(), 2);
        }
        // The hidden frame still samples the upper paint and reports its owner.
        let invalid = load(&stacked.replace(
            r##"<solid color="#0000FFFF"/>"##,
            r##"<gradient type="linear" x1="0" y1="0" x2="0" y2="0">
                  <stop offset="0" stop-color="#0000FFFF"/>
                  <stop offset="1" stop-color="#FFFFFFFF"/>
                </gradient>"##,
        ))?;
        for frame in [0, 1] {
            let error = center_pixel(&invalid, frame).unwrap_err();
            let message = format!("{error:#}");
            assert!(
                message.contains("<gradient>: linear gradient endpoints must differ"),
                "{message}"
            );
        }
        let oversized = load(&child.replace("stroke-width=\"4\"", "stroke-width=\"1e9\""))?;
        let error = center_pixel(&oversized, 0).unwrap_err();
        assert!(format!("{error:#}").contains("too many points"));
        Ok(())
    }

    #[test]
    fn hidden_group_preserves_device_checks_through_nested_references() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/brush-strokes/gate.nothing");
        let root = r##"<scene width="200" height="200" frame-rate="24" background="#004488FF">
          <group id="gate" opacity="0">
            <sequence href="middle.nothing" begin="0f" dur="1f" source-start="0s"/>
          </group>
        </scene>"##;
        let middle = r#"<scene width="200" height="200" frame-rate="24">
          <sequence href="inner.nothing" begin="0f" dur="1f" source-start="0s"/>
        </scene>"#;
        let draw = |kind: &str| -> Result<_> {
            let inner = format!(
                r##"<scene width="200" height="200">
              <shape><line x1="90" y1="100" x2="110" y2="100"/>
                <stroke stroke-width="240">
                  <brush {kind} href="./tonal/assets/even.png"/>
                  <paint><solid color="#FF0000FF"/></paint>
                </stroke>
              </shape>
            </scene>"##
            );
            let scene = Scene::prepare(
                Arc::new(NcfDocument::parse(&path, root.to_owned())?),
                Arc::default(),
                &mut |p| {
                    let source = if p.ends_with("middle.nothing") {
                        middle
                    } else {
                        &inner
                    };
                    NcfDocument::parse(p, source.to_owned()).map(Arc::new)
                },
                &mut |_| {},
            )?;
            EMPTY_GROUP_CLIPS.set(0);
            scene.paint_rig_cpu(0, FrameRate(24, 1))
        };
        let (_, rgba) = draw(r#"type="stretch""#)?;
        assert_eq!(EMPTY_GROUP_CLIPS.get(), 1);
        assert!(rgba.chunks_exact(4).all(|p| p == [0, 68, 136, 255]));
        let error = draw(r#"type="scatter" spacing="0.01""#).unwrap_err();
        assert!(format!("{error:#}").contains("scattered artwork needs too many samples"));
        assert_eq!(EMPTY_GROUP_CLIPS.get(), 0);
        Ok(())
    }

    #[test]
    fn scatter_device_work_limit_reports_at_brush() -> Result<()> {
        // The point budget accepts the 2,001 copies. Only when drawing the
        // tone mask is the actual device clip known for the visit budget.
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/brush-strokes/dense.nothing");
        let xml = r##"<scene width="200" height="200" frame-rate="24">
            <shape><line x1="90" y1="100" x2="110" y2="100"/>
              <stroke stroke-width="240">
                <brush type="scatter" href="./tonal/assets/even.png" spacing="0.01"/>
                <paint><solid color="#14120FFF"/></paint>
              </stroke>
            </shape>
        </scene>"##;
        // A zero-opacity rig still owes the same device-dependent diagnostic.
        let hidden = xml
            .replace("<shape>", r#"<group id="gate" opacity="0"><shape>"#)
            .replace("</shape>", "</shape></group>");
        for xml in [xml.to_owned(), hidden] {
            let scene = Scene::prepare(
                Arc::new(NcfDocument::parse(path.clone(), xml.clone())?),
                Arc::default(),
                &mut |_| unreachable!(),
                &mut |_| {},
            )?;
            let error = scene
                .paint_frame(
                    [200, 200],
                    SampleTime::at(0, None, 0),
                    FrameRate(24, 1),
                    true,
                    &RefCell::default(),
                    None,
                )
                .err()
                .context("expected dense brush to exceed the visit limit")?;
            let message = format!("{error:#}");
            assert!(
                brush_diagnostic_matches(
                    &path,
                    &roxmltree::Document::parse(&xml)?,
                    &message,
                    "diag <brush> scattered artwork needs too many samples",
                ),
                "{message}"
            );
        }
        Ok(())
    }

    #[test]
    fn inactive_brush_tracks_restore_omitted_values() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/brush-strokes/tracks.nothing");
        let doc = NcfDocument::parse(
            path,
            r##"<scene width="340" height="160" frame-rate="24">
              <shape><line x1="20" y1="30" x2="320" y2="30"/>
                <stroke stroke-width="40">
                  <brush type="stretch" href="./slice/assets/ends.svg">
                    <animate attributeName="slice">
                      <key frame="3" value="10" ease="hold"/><key frame="12" value="10"/>
                    </animate>
                  </brush>
                  <paint><solid color="#FFFFFFFF"/></paint>
                </stroke>
              </shape>
              <shape><line x1="20" y1="80" x2="320" y2="80"/>
                <stroke stroke-width="40">
                  <animate attributeName="stroke-profile-widths">
                    <key frame="3" value="0.5" ease="hold"/><key frame="12" value="0.5"/>
                  </animate>
                  <brush type="stretch" href="./assets/box.svg"/>
                  <paint><solid color="#FFFFFFFF"/></paint>
                </stroke>
              </shape>
              <shape><line x1="20" y1="130" x2="320" y2="130"/>
                <stroke stroke-width="40" stroke-profile-widths="0 1">
                  <animate attributeName="stroke-profile-positions">
                    <key frame="3" value="0 0.5" ease="hold"/><key frame="12" value="0 0.5"/>
                  </animate>
                  <brush type="stretch" href="./assets/box.svg"/>
                  <paint><solid color="#FFFFFFFF"/></paint>
                </stroke>
              </shape>
            </scene>"##
                .to_owned(),
        )?;
        let scene = Scene::prepare(
            Arc::new(doc),
            Arc::default(),
            &mut |_| unreachable!(),
            &mut |_| {},
        )?;
        // When active, the head shortens from 30 to 20, the second stroke
        // halves in width and the third reaches full width at its midpoint.
        for (frame, expected) in [(0, [255, 255, 0]), (3, [0, 0, 255]), (12, [255, 255, 0])] {
            let raster = scene.paint_frame(
                [340, 160],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::default(),
                None,
            )?;
            let samples = [(45, 45), (170, 95), (170, 145)].map(|(x, y)| pixel(&raster, x, y)[3]);
            assert_eq!(samples, expected, "frame {frame}");
        }
        Ok(())
    }

    /// A mask whose source carries the trim uncovers a finished mark where
    /// a trim on the brushed stroke would refit it. The standalone preview
    /// does not draw a stroked mask source, so only the native renderer runs this case.
    #[test]
    fn a_mask_uncovers_a_finished_brushed_mark() -> Result<()> {
        let checked = brush_cases("masked")?;
        ensure!(checked == 10, "{checked} expectations ran, not 10");
        Ok(())
    }

    /// A width profile sets the width of a brushed mark along each piece.
    #[test]
    fn width_profiles_meet_the_shared_cases() -> Result<()> {
        let checked = brush_cases("profile")?;
        ensure!(checked == 64, "{checked} expectations ran, not 64");
        Ok(())
    }

    /// Protected ends keep their proportions while the middle stretches.
    #[test]
    fn protected_ends_meet_the_shared_cases() -> Result<()> {
        let checked = brush_cases("slice")?;
        ensure!(checked == 79, "{checked} expectations ran, not 79");
        Ok(())
    }

    /// A brushed span of more than one lap runs past its own start.
    #[test]
    fn loops_that_run_past_their_start_meet_the_shared_cases() -> Result<()> {
        let checked = brush_cases("loop")?;
        ensure!(checked == 33, "{checked} expectations ran, not 33");
        Ok(())
    }

    /// One brushed piece runs at most 64 laps, and a span beyond is reported.
    #[test]
    fn a_brushed_span_beyond_the_lap_limit_is_reported() -> Result<()> {
        let cases =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ncf/conformance/brush-strokes/loop");
        let scratch = tempfile::tempdir()?;
        std::fs::create_dir(scratch.path().join("assets"))?;
        std::fs::copy(
            cases.join("assets/rise.svg"),
            scratch.path().join("assets/rise.svg"),
        )?;
        let original = std::fs::read_to_string(cases.join("01-overlap.nothing"))?;
        let paint = |end: &str| -> Result<()> {
            let path = scratch.path().join("laps.nothing");
            std::fs::write(&path, original.replace(r#"end="1.25""#, end))?;
            let scene = Scene::prepare(
                Arc::new(NcfDocument::open(&path)?),
                Arc::default(),
                &mut |path| NcfDocument::open(path).map(Arc::new),
                &mut |_| {},
            )?;
            scene.paint_frame(
                [200, 200],
                SampleTime::at(0, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::default(),
                None,
            )?;
            Ok(())
        };
        paint(r#"end="64""#)?;
        let error = format!("{:#}", paint(r#"end="65""#).unwrap_err());
        ensure!(
            error.contains("<trim>") && error.contains("at most 64 laps"),
            "{error}"
        );
        Ok(())
    }

    /// A brushed stroke that would build more points than the renderer allows is
    /// reported at its brush, before the points are made.
    #[test]
    fn a_brushed_stroke_beyond_the_point_limit_is_reported() -> Result<()> {
        let cases =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ncf/conformance/brush-strokes/loop");
        let scratch = tempfile::tempdir()?;
        std::fs::create_dir(scratch.path().join("assets"))?;
        std::fs::copy(
            cases.join("assets/rise.svg"),
            scratch.path().join("assets/rise.svg"),
        )?;
        let original = std::fs::read_to_string(cases.join("01-overlap.nothing"))?;
        let path = scratch.path().join("wide.nothing");
        std::fs::write(
            &path,
            original.replace(r#"stroke-width="20""#, r#"stroke-width="1e9""#),
        )?;
        let scene = Scene::prepare(
            Arc::new(NcfDocument::open(&path)?),
            Arc::default(),
            &mut |path| NcfDocument::open(path).map(Arc::new),
            &mut |_| {},
        )?;
        let error = scene
            .paint_frame(
                [200, 200],
                SampleTime::at(0, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::default(),
                None,
            )
            .map(|_| ())
            .unwrap_err();
        let error = format!("{error:#}");
        ensure!(
            error.contains("<brush>") && error.contains("too many points"),
            "{error}"
        );
        Ok(())
    }

    /// Tonal artwork lays the stroke's paint by the alpha of a PNG image.
    #[test]
    fn tonal_brushes_meet_the_shared_cases() -> Result<()> {
        let checked = brush_cases("tonal")?;
        ensure!(checked == 167, "{checked} expectations ran, not 167");
        Ok(())
    }
}
