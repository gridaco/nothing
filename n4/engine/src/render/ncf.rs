//! Sample a prepared NCF scene into the native compositor's artwork texture.
mod attach;
mod filter;
mod geometry;
mod media;
mod paint;
mod text;

use crate::{
    MAX_SURFACE_DIMENSION,
    graphics::{Blend, Content, Graphic, Raster, SampleTime},
    media::{IndexedVideo, VideoReader},
    project::{FrameRate, normalize},
};
use anyhow::{Context, Result, bail, ensure};
use n4_format::{
    fonts::FontBindings,
    ncf::{self, ExactTime, FrameRate as AuthoredRate, NcfDocument, Sample},
};
use roxmltree::Node;
use skia_safe::{
    BlendMode, Canvas, ClipOp, Color, Color4f, ColorSpace, Image, Matrix, Paint, Path as SkPath,
    Rect, canvas::SaveLayerRec, luma_color_filter,
};
#[cfg(feature = "host-audio")]
use skia_safe::{Contains, Point};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    fmt,
    hash::{Hash, Hasher},
    ops::Range,
    path::{Path, PathBuf},
    sync::Arc,
};

pub struct Scene {
    file: Arc<SceneFile>,
    fonts: Arc<FontBindings>,
    media: Vec<Arc<media::Picture>>,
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
        self.file == other.file && self.fonts == other.fonts
    }
}

impl Eq for Scene {}

impl Hash for Scene {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.file.hash(state);
        self.fonts.hash(state);
    }
}

struct SceneFile {
    doc: Arc<NcfDocument>,
    picture_source: Vec<PictureToken>,
    viewport: Option<[f64; 2]>,
    rate: Option<AuthoredRate>,
    placements: BTreeMap<usize, ncf::Placement>,
    references: BTreeMap<String, Arc<SceneFile>>,
    images: BTreeMap<String, paint::Picture>,
    media: BTreeMap<String, Arc<media::Picture>>,
    still: bool,
    static_prefix: usize,
}

impl PartialEq for SceneFile {
    fn eq(&self, other: &Self) -> bool {
        self.doc.path() == other.doc.path()
            && self.picture_source == other.picture_source
            && self.references == other.references
            && self.images == other.images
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
        let mut preparation = Preparation {
            load,
            observe,
            stack: BTreeSet::new(),
            loaded: BTreeMap::new(),
            media: BTreeMap::new(),
        };
        let file = preparation.file(document)?;
        Ok(Self {
            file,
            fonts,
            media: preparation.media.into_values().collect(),
        })
    }

    pub(crate) fn document(&self) -> &Arc<NcfDocument> {
        &self.file.doc
    }

    /// Check the authored font cascade without constructing a picture or using a GPU.
    pub(crate) fn validate_fonts(&self) -> Result<()> {
        let mut pending = vec![self.file.as_ref()];
        let mut visited = BTreeSet::new();
        while let Some(file) = pending.pop() {
            if !visited.insert(file.doc.path()) {
                continue;
            }
            let xml = file.doc.xml();
            let viewport = file.viewport.unwrap_or([1., 1.]);
            let host = attach::Host::scene(view_rect(viewport)?);
            let ctx = PictureContext {
                file,
                fonts: &self.fonts,
                sample: Sample {
                    time: None,
                    rate: file.rate.as_ref(),
                },
                viewport,
                host: &host,
                reader: None,
            };
            for node in xml.descendants().filter(|node| node.has_tag_name("text")) {
                text::validate_base_fonts(&ctx, node)?;
            }
            pending.extend(file.references.values().map(AsRef::as_ref));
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

    pub(super) fn has_static_prefix(&self) -> bool {
        !self.is_still() && self.file.static_prefix != 0
    }

    pub(super) fn paint_frame(
        &self,
        viewport: [u32; 2],
        time: SampleTime,
        fps: FrameRate,
        scale_to_output: bool,
        reader: &RefCell<VideoReader>,
    ) -> Result<Raster> {
        let (size, draw) =
            self.frame_drawing(viewport, time, fps, scale_to_output, reader, 0..usize::MAX)?;
        super::path::rasterize_in(size, [0; 2], Some(ColorSpace::new_srgb()), draw)
    }

    pub(super) fn paint_frame_on(
        &self,
        skia: &mut super::skia_gpu::SkiaGpu,
        viewport: [u32; 2],
        time: SampleTime,
        fps: FrameRate,
        scale_to_output: bool,
        reader: &RefCell<VideoReader>,
        prefix: Option<&Image>,
    ) -> Result<super::skia_gpu::Texture> {
        let start = prefix.map_or(0, |_| self.file.static_prefix);
        let (size, draw) = self.frame_drawing(
            viewport,
            time,
            fps,
            scale_to_output,
            reader,
            start..usize::MAX,
        )?;
        skia.paint_srgb(size, [0; 2], |canvas| {
            if let Some(prefix) = prefix {
                canvas.draw_image(prefix, (0., 0.), None);
            }
            draw(canvas)
        })
    }

    pub(super) fn paint_prefix_on(
        &self,
        skia: &mut super::skia_gpu::SkiaGpu,
        viewport: [u32; 2],
        scale_to_output: bool,
        reader: &RefCell<VideoReader>,
    ) -> Result<Option<Image>> {
        if !self.has_static_prefix() {
            return Ok(None);
        }
        let (size, draw) = self.frame_drawing(
            viewport,
            SampleTime::at(0, None, 0),
            FrameRate(1, 1),
            scale_to_output,
            reader,
            0..self.file.static_prefix,
        )?;
        skia.paint_image_srgb(size, draw).map(Some)
    }

    fn frame_drawing<'a>(
        &'a self,
        viewport: [u32; 2],
        time: SampleTime,
        fps: FrameRate,
        scale_to_output: bool,
        reader: &'a RefCell<VideoReader>,
        drawables: Range<usize>,
    ) -> Result<([u32; 2], impl FnOnce(&Canvas) -> Result<()> + 'a)> {
        let time = time.exact_seconds(fps);
        let inherited = viewport.map(f64::from);
        let authored = self.file.viewport.unwrap_or(inherited);
        let size = if scale_to_output {
            viewport
        } else {
            ensure!(
                authored
                    .iter()
                    .all(|&n| n.ceil() <= f64::from(MAX_SURFACE_DIMENSION)),
                "{}: NCF canvas exceeds native surface limits",
                self.file.doc.path().display(),
            );
            authored.map(|n| n.ceil() as u32)
        };
        Ok((size, move |canvas: &Canvas| {
            if scale_to_output && size != authored.map(|n| n.ceil() as u32) {
                canvas.scale((
                    (f64::from(size[0]) / authored[0]) as f32,
                    (f64::from(size[1]) / authored[1]) as f32,
                ));
            }
            draw_scene(
                canvas,
                &self.file,
                &self.fonts,
                &time,
                authored,
                reader,
                drawables,
            )
        }))
    }

    pub(super) fn media_profiles<'a>(&'a self, profiles: &mut Vec<&'a IndexedVideo>) {
        profiles.extend(self.media.iter().filter_map(|asset| asset.index()));
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn hit(
        &self,
        viewport: [u32; 2],
        time: &ExactTime,
        point: [f32; 2],
    ) -> Result<Option<Vec<usize>>> {
        let xml = self.file.doc.xml();
        let root = xml.root_element();
        let viewport = self
            .file
            .viewport
            .unwrap_or_else(|| viewport.map(f64::from));
        let bounds = view_rect(viewport)?;
        let host = attach::Host::scene(bounds);
        let ctx = PictureContext {
            file: &self.file,
            fonts: &self.fonts,
            sample: Sample {
                time: Some(time),
                rate: self.file.rate.as_ref(),
            },
            viewport,
            host: &host,
            reader: None,
        };
        if !bounds.contains(Point::new(point[0], point[1])) {
            return Ok(None);
        }
        let inverse = ctx
            .camera_view(root)?
            .invert()
            .with_context(|| ctx.error(root, "camera view cannot be inverted"))?;
        let world = inverse.map_point(Point::new(point[0], point[1]));
        pick_children(&ctx, root, [world.x, world.y])
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn bounds(
        &self,
        viewport: [u32; 2],
        time: &ExactTime,
        elements: &[usize],
    ) -> Result<Option<[f32; 4]>> {
        let xml = self.file.doc.xml();
        let root = xml.root_element();
        let viewport = self
            .file
            .viewport
            .unwrap_or_else(|| viewport.map(f64::from));
        let host = attach::Host::scene(view_rect(viewport)?);
        let ctx = PictureContext {
            file: &self.file,
            fonts: &self.fonts,
            sample: Sample {
                time: Some(time),
                rate: self.file.rate.as_ref(),
            },
            viewport,
            host: &host,
            reader: None,
        };
        let bounds = selected_bounds(&ctx, root, elements, &ctx.camera_view(root)?)?;
        Ok(bounds.map(|r| [r.left, r.top, r.right, r.bottom]))
    }
}

struct Preparation<'a> {
    load: &'a mut dyn FnMut(&Path) -> Result<Arc<NcfDocument>>,
    observe: &'a mut dyn FnMut(&Path),
    stack: BTreeSet<PathBuf>,
    loaded: BTreeMap<PathBuf, Arc<SceneFile>>,
    media: BTreeMap<PathBuf, Arc<media::Picture>>,
}

impl Preparation<'_> {
    fn file(&mut self, doc: Arc<NcfDocument>) -> Result<Arc<SceneFile>> {
        // A scene's authored directory determines its relative references.
        // Two aliases of the same file can therefore resolve different dependencies.
        let key = normalize(doc.path());
        if let Some(file) = self.loaded.get(&key) {
            return Ok(Arc::clone(file));
        }
        ensure!(
            self.stack.insert(key.clone()),
            "{}: recursive NCF scene reference",
            doc.path().display()
        );
        ensure!(
            self.stack.len() <= 128,
            "{}: NCF reference nesting exceeds 128 scenes",
            doc.path().display()
        );
        doc.validate()?;
        let mut references = BTreeMap::new();
        let mut images = BTreeMap::new();
        let mut media = BTreeMap::new();
        let mut placements = BTreeMap::new();
        let viewport;
        let rate;
        let picture_source;
        let still;
        let static_prefix;
        {
            let xml = doc.xml();
            let root = xml.root_element();
            picture_source = picture_tokens(root);
            viewport = ncf::viewport(root)?;
            rate = ncf::scene_rate(root)?;
            still = !time_dependent(root);
            // A varying scene background or camera would change the pixels of
            // even unanimated drawables. Keep the cached prefix in output space.
            static_prefix = if elements(root).any(|child| {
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
            for node in xml.descendants().filter(Node::is_element) {
                let name = node.tag_name().name();
                let placement = if name == "sequence" {
                    let rate = rate.as_ref().context("validated sequence rate")?;
                    let placement = ncf::placement(node, rate)?;
                    Some(placements.entry(node.range().start).or_insert(placement))
                } else {
                    None
                };
                let Some(href) = node.attribute("href") else {
                    continue;
                };
                if !matches!(name, "sequence" | "image") {
                    continue;
                }
                let path = normalize(
                    &doc.resolve_reference(href)
                        .with_context(|| ncf::location(doc.path(), node))?,
                );
                (self.observe)(&path);
                if name == "sequence" && is_ncf(&path) {
                    if !references.contains_key(href) {
                        let child =
                            (self.load)(&path).with_context(|| ncf::location(doc.path(), node))?;
                        let child = self
                            .file(child)
                            .with_context(|| ncf::location(doc.path(), node))?;
                        references.insert(href.to_owned(), child);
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
                            let picture = media::Picture::open(&path)
                                .with_context(|| ncf::location(doc.path(), node))?;
                            Arc::clone(entry.insert(Arc::new(picture)))
                        }
                    };
                    picture
                        .validate(placement, explicitly_muted(node))
                        .with_context(|| ncf::location(doc.path(), node))?;
                    media.insert(href.to_owned(), picture);
                }
            }
        }
        self.stack.remove(&key);
        let file = Arc::new(SceneFile {
            doc,
            picture_source,
            viewport,
            rate,
            placements,
            references,
            images,
            media,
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
fn picture_tokens(root: Element<'_, '_>) -> Vec<PictureToken> {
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
                    attr.namespace().is_none() && ncf::is_core_attribute(name, attr.name())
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

fn is_ncf(path: &Path) -> bool {
    path.extension()
        .is_some_and(|name| name.eq_ignore_ascii_case("nothing"))
}

fn explicitly_muted(node: Element<'_, '_>) -> bool {
    node.attribute("gain")
        .is_some_and(|value| ncf::finite(value).is_ok_and(|gain| gain == 0.))
        && !elements(node).any(|child| {
            child.has_tag_name("animate") && child.attribute("attributeName") == Some("gain")
        })
}

type Element<'a, 'input> = Node<'a, 'input>;

struct PictureContext<'a> {
    file: &'a SceneFile,
    fonts: &'a FontBindings,
    sample: Sample<'a>,
    viewport: [f64; 2],
    host: &'a attach::Host,
    reader: Option<&'a RefCell<VideoReader>>,
}

impl PictureContext<'_> {
    fn error(&self, node: Element<'_, '_>, diagnostic: impl fmt::Display) -> anyhow::Error {
        anyhow::anyhow!(
            "{}: {diagnostic}",
            ncf::location(self.file.doc.path(), node)
        )
    }

    fn scalar(&self, node: Element<'_, '_>, name: &str, default: f64) -> Result<f32> {
        let value = self.sample.scalar(node, name, Some(default))?;
        finite_scalar(value)
            .with_context(|| self.error(node, format!("{name} exceeds native coordinates")))
    }

    fn required(&self, node: Element<'_, '_>, name: &str) -> Result<f32> {
        let value = self.sample.scalar(node, name, None)?;
        finite_scalar(value)
            .with_context(|| self.error(node, format!("{name} exceeds native coordinates")))
    }

    fn string(&self, node: Element<'_, '_>, name: &str, default: &str) -> Result<String> {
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

    fn mapped<'a>(&'a self, time: &'a ExactTime) -> PictureContext<'a> {
        PictureContext {
            sample: Sample {
                time: Some(time),
                rate: self.sample.rate,
            },
            file: self.file,
            fonts: self.fonts,
            viewport: self.viewport,
            host: self.host,
            reader: self.reader,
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

fn draw_scene(
    canvas: &Canvas,
    file: &SceneFile,
    fonts: &FontBindings,
    time: &ExactTime,
    viewport: [f64; 2],
    reader: &RefCell<VideoReader>,
    drawables: Range<usize>,
) -> Result<()> {
    let xml = file.doc.xml();
    let root = xml.root_element();
    let bounds = view_rect(viewport)?;
    let host = attach::Host::scene(bounds);
    let ctx = PictureContext {
        file,
        fonts,
        sample: Sample {
            time: Some(time),
            rate: file.rate.as_ref(),
        },
        viewport,
        host: &host,
        reader: Some(reader),
    };
    let state = canvas.save();
    let result = (|| {
        canvas.clip_rect(bounds, ClipOp::Intersect, true);
        if drawables.start == 0 {
            let background = ctx.color(root, "background")?;
            if background.a > 0. {
                let mut brush = Paint::default();
                brush.set_color4f(background, None);
                canvas.draw_rect(bounds, &brush);
            }
        }
        canvas.concat(&ctx.camera_view(root)?);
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

fn elements<'a, 'input>(
    node: Element<'a, 'input>,
) -> impl DoubleEndedIterator<Item = Element<'a, 'input>> {
    node.children().filter(Node::is_element)
}

fn child<'a, 'input>(node: Element<'a, 'input>, name: &str) -> Option<Element<'a, 'input>> {
    elements(node).find(|n| n.has_tag_name(name))
}

fn is_drawable(node: Element<'_, '_>) -> bool {
    matches!(node.tag_name().name(), "shape" | "group" | "sequence")
}

fn time_dependent(node: Element<'_, '_>) -> bool {
    node.descendants()
        .any(|node| node.has_tag_name("animate") || node.has_tag_name("sequence"))
}

fn draw_children(canvas: &Canvas, ctx: &PictureContext<'_>, node: Element<'_, '_>) -> Result<()> {
    for element in elements(node).filter(|&n| is_drawable(n)) {
        draw_owner(canvas, ctx, element)?;
    }
    Ok(())
}

fn transform(ctx: &PictureContext<'_>, node: Element<'_, '_>) -> Result<Option<Matrix>> {
    let [sx, sy] = [
        ctx.scalar(node, "scale-x", 1.)?,
        ctx.scalar(node, "scale-y", 1.)?,
    ];
    if sx == 0. || sy == 0. {
        return Ok(None);
    }
    let [px, py] = [
        ctx.scalar(node, "pivot-x", 0.)?,
        ctx.scalar(node, "pivot-y", 0.)?,
    ];
    let [tx, ty] = [
        ctx.scalar(node, "translate-x", 0.)?,
        ctx.scalar(node, "translate-y", 0.)?,
    ];
    let skew = ctx.scalar(node, "skew-x", 0.)?;
    ensure!(
        (-90. ..90.).contains(&skew) && skew != -90.,
        "{}",
        ctx.error(node, "skew-x must be between -90 and 90 degrees")
    );
    let k = skew.to_radians().tan();
    let (s, c) = ctx.scalar(node, "rotate", 0.)?.to_radians().sin_cos();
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

fn draw_owner(canvas: &Canvas, ctx: &PictureContext<'_>, node: Element<'_, '_>) -> Result<()> {
    let name = node.tag_name().name();
    let sample = if name == "sequence" {
        let Some(source) = ctx.placement_time(node)? else {
            return Ok(());
        };
        Some(source)
    } else {
        None
    };
    let Some(matrix) = transform(ctx, node)? else {
        return Ok(());
    };
    let opacity = ctx.scalar(node, "opacity", 1.)?;
    ensure!(
        (0. ..=1.).contains(&opacity),
        "{}",
        ctx.error(node, "opacity must be in [0, 1]")
    );
    if opacity == 0. {
        return Ok(());
    }
    let state = canvas.save();
    canvas.concat(&matrix);
    let result = (|| -> Result<()> {
        let mask = child(node, "mask");
        // Isolate each drawable, including paint stacks with a non-normal bottom paint.
        // Mask coverage and opacity affect the assembled picture exactly once.
        canvas.save_layer_alpha_f(None, opacity);
        let filter = child(node, "filter")
            .map(|filter| filter::begin(canvas, ctx, filter))
            .transpose()?
            .flatten();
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
        let host = geometry.as_ref().map(|(_, g)| attach::Host::shape(g));
        let local_ctx = host.as_ref().map(|host| ctx.with_host(host));
        let ctx = local_ctx.as_ref().unwrap_or(ctx);
        match name {
            "shape" => {
                let (element, geometry) = geometry.as_ref().expect("sampled shape geometry");
                draw_shape(canvas, ctx, node, *element, geometry)?;
            }
            "group" => draw_children(canvas, ctx, node)?,
            "sequence" => {
                let source = sample.as_ref().expect("sampled placement");
                if let Some(href) = node.attribute("href") {
                    let reader = ctx.reader.expect("picture-sampling decoder");
                    if let Some(file) = ctx.file.references.get(href) {
                        let viewport = file.viewport.unwrap_or(ctx.viewport);
                        draw_scene(
                            canvas,
                            file,
                            ctx.fonts,
                            source,
                            viewport,
                            reader,
                            0..usize::MAX,
                        )?;
                    } else {
                        let picture =
                            ctx.file.media.get(href).with_context(|| {
                                ctx.error(node, "missing prepared sequence source")
                            })?;
                        picture.draw(canvas, &mut reader.borrow_mut(), source)?;
                    }
                } else {
                    draw_children(canvas, &ctx.mapped(source), node)?;
                }
            }
            _ => unreachable!("validated NCF drawable"),
        }
        if let Some(state) = filter {
            canvas.restore_to_count(state);
        }
        if let Some(mask) = mask {
            draw_mask(canvas, ctx, mask)?;
        }
        Ok(())
    })();
    canvas.restore_to_count(state);
    result.with_context(|| ncf::location(ctx.file.doc.path(), node))
}

fn draw_shape(
    canvas: &Canvas,
    ctx: &PictureContext<'_>,
    shape: Element<'_, '_>,
    node: Element<'_, '_>,
    geometry: &geometry::Geometry<'_, '_>,
) -> Result<()> {
    let attachments = || elements(shape).filter(|&n| is_drawable(n));
    for drawable in attachments().filter(|n| n.range().start < node.range().start) {
        draw_owner(canvas, ctx, drawable)?;
    }
    filter::box_shadows(canvas, ctx, shape, node, &geometry.path, false)?;
    for (coverage, fill) in &geometry.fills {
        paint::stack(canvas, ctx, *fill, coverage, geometry.paint_bounds)?;
    }
    if let Some(fill) = child(shape, "fill").filter(|_| !node.has_tag_name("text")) {
        paint::stack(canvas, ctx, fill, &geometry.path, geometry.paint_bounds)?;
    }
    filter::box_shadows(canvas, ctx, shape, node, &geometry.path, true)?;
    for stroke in elements(shape).filter(|n| n.has_tag_name("stroke")) {
        let coverage = geometry::stroke(ctx, stroke, geometry)
            .with_context(|| ncf::location(ctx.file.doc.path(), stroke))?;
        paint::stack(canvas, ctx, stroke, &coverage, geometry.paint_bounds)?;
    }
    for drawable in attachments().filter(|n| n.range().start > node.range().start) {
        draw_owner(canvas, ctx, drawable)?;
    }
    Ok(())
}

fn draw_mask(canvas: &Canvas, ctx: &PictureContext<'_>, mask: Element<'_, '_>) -> Result<()> {
    let source = child(mask, "shape").with_context(|| ctx.error(mask, "mask needs one shape"))?;
    let kind = ctx.string(mask, "type", "")?;
    let mut brush = Paint::default();
    brush.set_blend_mode(BlendMode::DstIn);
    if kind == "luminance" {
        brush.set_color_filter(luma_color_filter::new());
    }
    let state = canvas.save_layer(&SaveLayerRec::default().paint(&brush));
    let result = match kind.as_str() {
        "geometry" => (|| {
            let path = geometry_path(ctx, source)?;
            let mut coverage = Paint::default();
            coverage.set_color(Color::WHITE).set_anti_alias(true);
            canvas.draw_path(&path, &coverage);
            Ok(())
        })(),
        "luminance" | "alpha" => draw_owner(canvas, ctx, source),
        _ => bail!("{}", ctx.error(mask, "unknown mask type")),
    };
    canvas.restore_to_count(state);
    result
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
    ensure!(
        geometry.kind != "path" || !geometry::compound(&geometry.path),
        "{}",
        ctx.error(
            shape,
            "compound path coverage as a geometry mask is outside NCF Level 1"
        )
    );
    geometry
        .path
        .try_make_transform(&matrix)
        .with_context(|| ctx.error(shape, "transformed geometry exceeds native coordinates"))
}

#[cfg(feature = "host-audio")]
fn pick_children(
    ctx: &PictureContext<'_>,
    parent: Element<'_, '_>,
    point: [f32; 2],
) -> Result<Option<Vec<usize>>> {
    pick_children_where(ctx, parent, point, |_| true)
}

#[cfg(feature = "host-audio")]
fn pick_children_where(
    ctx: &PictureContext<'_>,
    parent: Element<'_, '_>,
    point: [f32; 2],
    include: impl Fn(Element<'_, '_>) -> bool,
) -> Result<Option<Vec<usize>>> {
    let nodes = elements(parent);
    let indexes = (0..elements(parent).count()).rev();
    for (node, index) in nodes
        .rev()
        .zip(indexes)
        .filter(|&(n, _)| is_drawable(n) && include(n))
    {
        let source = if node.has_tag_name("sequence") {
            let Some(source) = ctx.placement_time(node)? else {
                continue;
            };
            Some(source)
        } else {
            None
        };
        let Some(matrix) = transform(ctx, node)?.and_then(|m| m.invert()) else {
            continue;
        };
        let local = matrix.map_point(Point::new(point[0], point[1]));
        if ctx.scalar(node, "opacity", 1.)? == 0. {
            continue;
        }
        let shape_geometry = if node.has_tag_name("shape") {
            let geometry = geometry::element(node)?;
            Some((geometry, geometry::resolve(ctx, geometry, true)?))
        } else {
            None
        };
        let host = shape_geometry.as_ref().map(|(_, g)| attach::Host::shape(g));
        let inner = host.as_ref().map(|host| ctx.with_host(host));
        let ctx = inner.as_ref().unwrap_or(ctx);
        if let Some(mask) = child(node, "mask")
            && !mask_covers(ctx, mask, local)?
        {
            continue;
        }
        let mut hit = match node.tag_name().name() {
            "shape" => {
                let (geometry_node, geometry) =
                    shape_geometry.as_ref().expect("sampled shape geometry");
                pick_shape(ctx, node, *geometry_node, geometry, local)?
            }
            "group" => pick_children(ctx, node, [local.x, local.y])?,
            "sequence" if node.attribute("href").is_none() => pick_children(
                &ctx.mapped(source.as_ref().expect("sampled placement")),
                node,
                [local.x, local.y],
            )?,
            "sequence" => None,
            _ => unreachable!(),
        };
        if let Some(hit) = &mut hit {
            hit.insert(0, index);
            return Ok(Some(std::mem::take(hit)));
        }
    }
    Ok(None)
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
fn pick_shape(
    ctx: &PictureContext<'_>,
    shape: Element<'_, '_>,
    geometry_node: Element<'_, '_>,
    geometry: &geometry::Geometry<'_, '_>,
    point: Point,
) -> Result<Option<Vec<usize>>> {
    let local = [point.x, point.y];
    let later = |n: Element<'_, '_>| n.range().start > geometry_node.range().start;
    if let Some(hit) = pick_children_where(ctx, shape, local, later)? {
        return Ok(Some(hit));
    }
    let mut covered = if geometry_node.has_tag_name("text") {
        geometry
            .fills
            .iter()
            .any(|(coverage, _)| coverage.contains(point))
    } else {
        child(shape, "fill").is_some() && geometry.path.contains(point)
    };
    for stroke in elements(shape).filter(|n| n.has_tag_name("stroke")) {
        covered |= geometry::stroke(ctx, stroke, geometry)?.contains(point);
    }
    if covered {
        Ok(Some(Vec::new()))
    } else {
        pick_children_where(ctx, shape, local, |node| !later(node))
    }
}

#[cfg(feature = "host-audio")]
fn selected_bounds(
    ctx: &PictureContext<'_>,
    parent: Element<'_, '_>,
    path: &[usize],
    world: &Matrix,
) -> Result<Option<Rect>> {
    let Some((&index, rest)) = path.split_first() else {
        return Ok(None);
    };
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
    let world = Matrix::concat(world, &local);
    match node.tag_name().name() {
        "shape" => {
            let geometry = geometry::resolve(ctx, geometry::element(node)?, false)?;
            if !rest.is_empty() {
                let host = attach::Host::shape(&geometry);
                return selected_bounds(&ctx.with_host(&host), node, rest, &world);
            }
            let tight = |path: &SkPath| -> Result<Rect> {
                Ok(path
                    .try_make_transform(&world)
                    .context("selection exceeds native coordinates")?
                    .compute_tight_bounds())
            };
            let mut bounds = tight(&geometry.path)?;
            for stroke in elements(node).filter(|n| n.has_tag_name("stroke")) {
                bounds.join(tight(&geometry::stroke(ctx, stroke, &geometry)?)?);
            }
            Ok((!bounds.is_empty()).then_some(bounds))
        }
        "group" => selected_bounds(ctx, node, rest, &world),
        "sequence" if node.attribute("href").is_none() => selected_bounds(
            &ctx.mapped(source.as_ref().expect("sampled placement")),
            node,
            rest,
            &world,
        ),
        _ => Ok(None),
    }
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

    #[test]
    fn font_preflight_reports_its_authored_site() -> Result<()> {
        let scene = source(
            r#"<scene width="20" height="20">
            <shape><text font-family="Missing Typeface" font-size="12">A</text></shape>
            </scene>"#,
        )?;
        let error = format!("{:#}", scene.validate_fonts().unwrap_err());
        assert!(error.contains("test.nothing:2:"), "{error}");
        assert!(
            error.contains("<text>: missing font binding for \"Missing Typeface\" at weight 400"),
            "{error}"
        );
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
          <shape><rect x="6" y="3" width="2" height="2"/>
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
            assert_eq!(scene.hit(viewport, &time, [10.5, 3.5])?, Some(vec![3]));
            assert_eq!(scene.hit(viewport, &time, [7.5, 4.5])?, None);
            assert_eq!(
                scene.bounds(viewport, &time, &[3])?,
                Some([8., 2., 12., 6.])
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
          <shape><rect x="2" y="2" width="1" height="1"/>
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
        )?;
        assert_eq!(pixel(&picture, 5, 2), [0, 0, 255, 255]);
        assert_eq!(pixel(&picture, 6, 2), [0, 255, 0, 255]);
        assert_eq!(pixel(&picture, 10, 6), [255, 0, 0, 255]);
        assert_eq!(pixel(&picture, 14, 2), [0, 0, 255, 255]);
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
        )?;
        assert_eq!(pixel(&raster, 0, 0), [255, 0, 0, 255]);
        assert_eq!(pixel(&raster, 1, 0), [0, 255, 0, 255]);
        Ok(())
    }

    #[test]
    fn source_filters_feed_forward_before_mask_and_opacity() -> Result<()> {
        let scene = source(
            r##"<scene width="96" height="44">
          <shape opacity="0.5">
            <rect x="20" y="16" width="12" height="12"/>
            <fill><paint><solid color="#55E0B8FF"/></paint></fill>
            <filter>
              <drop-shadow dx="18" color="#FF0000FF"/>
              <drop-shadow dx="24" color="#0000FFFF"/>
            </filter>
            <mask type="geometry"><shape><rect x="44" y="16" width="12" height="12"/></shape></mask>
          </shape>
        </scene>"##,
        )?;
        let raster = scene.paint_frame(
            [96, 44],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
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
          <rect x="4" y="4" width="32" height="16"/>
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
          <rect x="20" y="16" width="12" height="12"/>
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
              <rect width="14" height="12"/>
              <fill><paint><solid color="#00FF00FF"/></paint></fill>
            </shape>
            <rect x="10" y="10" width="20" height="12"/>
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
          <rect width="16" height="16"/>
          <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
          <mask type="luminance"><shape>
            <rect x="4" y="4" width="8" height="8"/>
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
            let raster =
                scene.paint_frame([2, 1], SampleTime::at(frame, None, 0), fps, true, &reader)?;
            assert_eq!(
                [pixel(&raster, 0, 0), pixel(&raster, 1, 0)],
                expected,
                "frame {frame}"
            );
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
        )?;
        assert_eq!(pixel(&raster, 0, 0)[3], 255);
        for second in [
            r#"<sequence href="clip.mp4" begin="1f" dur="1f" source-start="0s"/>"#,
            r#"<sequence href="clip.mp4" begin="1f" dur="1f" source-start="0s" gain="0"><animate attributeName="gain"><key frame="0" value="0" ease="linear"/><key frame="1" value="1"/></animate></sequence>"#,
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
        let raster = rectangle.paint_frame([64, 64], time, fps, true, &RefCell::default())?;
        assert_eq!(pixel(&raster, 12, 12), [0xCD, 0x68, 0x43, 0xFF]);
        assert_eq!(pixel(&raster, 4, 4), [0; 4]);
        assert_eq!(pixel(&raster, 50, 20), [0; 4]);

        let font = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/fonts/PT_Serif/PTSerif-Bold.ttf");
        let cutout = fixture("conformance/cutout.nothing", &[("PT Serif", 700, &font)])?;
        let raster = cutout.paint_frame([304, 64], time, fps, true, &RefCell::default())?;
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
            )?;
            let observed = [(31, 64), (51, 56), (88, 64)].map(|(x, y)| pixel(&raster, x, y)[3]);
            assert_eq!(observed, expected, "frame {frame}");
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
            )?;
            assert_eq!(pixel(&raster, x, y), yellow, "frame {frame}");
        }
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
        )?;
        assert_eq!(pixel(&raster, 140, 40), [255, 194, 61, 255]);
        assert_eq!(pixel(&raster, 140, 65), [90, 209, 166, 255]);
        assert_eq!(pixel(&raster, 490, 125), [90, 209, 166, 255]);
        assert_eq!(pixel(&raster, 300, 160), [255, 194, 61, 255]);
        Ok(())
    }
}
