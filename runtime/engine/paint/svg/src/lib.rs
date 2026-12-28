//! Compile an immutable, resolved SVG tree to a Nothing picture. The caller
//! chooses the viewport and supplies already authorized raster images. This
//! crate neither fetches resources nor needs a graphics device.
mod filter;
mod path;
mod server;
#[cfg(test)]
mod tests;

use anyhow::{Context, Result, bail, ensure};
use nothing_picture::{
    Blend, Bounds, Drawing, Fill, Group, ImagePaint, ImageSource, Ink, Items, Kind, Mask, Merged,
    OpenGroup, Outline, Picture, Pixels, Place, Reading, Sampling, Shape,
};
use std::{collections::HashMap, sync::Arc};
use usvg::{Node, Transform};

/// One resolved viewport. Geometry and decoded images stay valid across
/// changes of crop and density. A responsive document gets a new tree when
/// its logical viewport changes.
pub struct Document {
    tree: Arc<usvg::Tree>,
    cache: Cache,
}

/// All pointer keys below refer into the same immutable tree, held by
/// `Document` for the lifetime of the cache.
#[derive(Default)]
struct Cache {
    paths: HashMap<usize, path::Geometry>,
    pixels: HashMap<usize, Pixels>,
    gradients: HashMap<(usize, u32), nothing_picture::Gradient>,
}

type Decode<'a> = dyn FnMut(&[u8]) -> Result<Pixels> + 'a;

impl Document {
    pub fn new(tree: Arc<usvg::Tree>) -> Self {
        Self {
            tree,
            cache: Cache::default(),
        }
    }

    /// Paint order, coordinates and resource grids are resolved here. The
    /// returned picture is complete and may outlive both tree and decoder.
    pub fn picture(
        &mut self,
        size: [u32; 2],
        transform: Transform,
        decode_png: &mut Decode<'_>,
    ) -> Result<Picture> {
        ensure!(
            transform.is_valid() && !size.contains(&0),
            "invalid artwork grid"
        );
        let mut compiler = Compiler {
            cache: &mut self.cache,
            decode_png,
            tiles: HashMap::new(),
            remaining: 1_000_000,
            remaining_pixels: 64 * 1024 * 1024,
        };
        let [w, h] = size.map(|v| v as f32);
        let frame = Frame {
            limit: usvg::Rect::from_xywh(-2. * w, -2. * h, 5. * w, 5. * h)
                .context("invalid SVG viewport")?,
            size,
            transform,
            depth: 0,
        };
        let items = compiler.nodes(self.tree.root(), frame, false)?;
        Ok(Picture::of(size, items))
    }
}

struct Compiler<'a> {
    cache: &'a mut Cache,
    decode_png: &'a mut Decode<'a>,
    tiles: HashMap<(usize, [u32; 2]), ImageSource>,
    remaining: usize,
    remaining_pixels: u64,
}

#[derive(Clone, Copy)]
struct Frame {
    /// Clip oversized filter regions even when they extend beyond their source.
    limit: usvg::Rect,
    size: [u32; 2],
    transform: Transform,
    /// Only nested resources need recursion. Ordinary groups use a flat walk.
    depth: u32,
}

impl Frame {
    fn placed(self, local: Transform) -> Self {
        Self {
            transform: self.transform.pre_concat(local),
            ..self
        }
    }

    fn nested(self) -> Result<Self> {
        ensure!(self.depth < 32, "SVG resources nested too deeply");
        Ok(Self {
            depth: self.depth + 1,
            ..self
        })
    }
}

fn place(t: Transform) -> Place {
    Place {
        across: [t.sx, t.kx, t.tx].map(f64::from),
        down: [t.ky, t.sy, t.ty].map(f64::from),
    }
}

fn rect(rect: usvg::NonZeroRect) -> Outline {
    Bounds {
        min: [rect.left(), rect.top()].map(f64::from),
        max: [rect.right(), rect.bottom()].map(f64::from),
    }
    .into()
}

fn draw(items: &mut Items, transform: Transform, shape: Shape, fill: Fill) {
    let ink = Ink {
        fill,
        blend: Blend::Normal,
    };
    items.push(
        place(transform),
        Kind::Drawing(Drawing {
            shape,
            inks: vec![ink],
        }),
    );
}

fn image(items: &mut Items, transform: Transform, source: ImageSource, sampling: Sampling) {
    let shape = Shape::Outline(Outline::from(Bounds::of(source.size().map(f64::from))).into());
    let paint = ImagePaint {
        sampling,
        ..ImagePaint::new(source, Place::HERE)
    };
    draw(items, transform, shape, Fill::Image(paint));
}

fn blend(mode: usvg::BlendMode) -> Blend {
    match mode {
        usvg::BlendMode::Normal => Blend::Normal,
        usvg::BlendMode::Multiply => Blend::Multiply,
        usvg::BlendMode::Screen => Blend::Screen,
        usvg::BlendMode::Overlay => Blend::Overlay,
        usvg::BlendMode::Darken => Blend::Darken,
        usvg::BlendMode::Lighten => Blend::Lighten,
        usvg::BlendMode::ColorDodge => Blend::ColorDodge,
        usvg::BlendMode::ColorBurn => Blend::ColorBurn,
        usvg::BlendMode::HardLight => Blend::HardLight,
        usvg::BlendMode::SoftLight => Blend::SoftLight,
        usvg::BlendMode::Difference => Blend::Difference,
        usvg::BlendMode::Exclusion => Blend::Exclusion,
        usvg::BlendMode::Hue => Blend::Hue,
        usvg::BlendMode::Saturation => Blend::Saturation,
        usvg::BlendMode::Color => Blend::Color,
        usvg::BlendMode::Luminosity => Blend::Luminosity,
        usvg::BlendMode::PlusLighter => Blend::PlusLighter,
    }
}

struct Cover(OpenGroup, Items, Reading);
impl Cover {
    fn close(self, items: &mut Items) {
        let group = Group {
            merged: Some(Merged::new(Blend::Normal)),
            ..Group::default()
        };
        items.close_masked(self.0, Place::HERE, group, self.1, self.2);
    }
}

enum Step<'a> {
    Children(std::slice::Iter<'a, Node>, Frame),
    End(OpenGroup, Group),
    Mask(Cover),
}

impl Compiler<'_> {
    fn charge(&mut self, count: usize) -> Result<()> {
        self.remaining = self
            .remaining
            .checked_sub(count)
            .context("SVG drawing is too complex")?;
        Ok(())
    }

    fn reserve(&mut self, [width, height]: [u32; 2]) -> Result<()> {
        ensure!(
            width.max(height) <= 8192,
            "SVG resource exceeds image dimensions"
        );
        self.remaining_pixels = self
            .remaining_pixels
            .checked_sub(u64::from(width) * u64::from(height))
            .context("SVG resources exceed the pixel budget")?;
        Ok(())
    }

    fn nodes(&mut self, root: &usvg::Group, frame: Frame, clipping: bool) -> Result<Items> {
        let mut items = Items::default();
        let mut todo = vec![Step::Children(root.children().iter(), frame)];
        while let Some(step) = todo.pop() {
            let (node, frame) = match step {
                Step::End(open, group) => {
                    items.close(open, Place::HERE, group);
                    continue;
                }
                Step::Mask(cover) => {
                    cover.close(&mut items);
                    continue;
                }
                Step::Children(mut children, frame) => {
                    let Some(node) = children.next() else {
                        continue;
                    };
                    todo.push(Step::Children(children, frame));
                    (node, frame)
                }
            };
            self.charge(1)?;
            match node {
                Node::Path(path) => self.path(path, frame, clipping, &mut items)?,
                Node::Image(raster) => {
                    if !clipping && raster.is_visible() {
                        self.raster(raster, frame, &mut items)?;
                    }
                }
                Node::Text(text) => {
                    todo.push(Step::Children(text.flattened().children().iter(), frame))
                }
                Node::Group(group) => {
                    let frame = frame.placed(group.transform());
                    if !frame.transform.is_valid() {
                        continue;
                    }
                    if !clipping && group.should_isolate() {
                        let about = Group {
                            merged: Some(Merged::new(blend(group.blend_mode()))),
                            opacity: group.opacity().get(),
                            ..Group::default()
                        };
                        todo.push(Step::End(items.open(), about));
                    }
                    if !clipping && !group.filters().is_empty() {
                        self.filtered(group, frame.nested()?, &mut items)?;
                    } else {
                        for cover in self.wrappers(group, frame, clipping, &mut items)? {
                            todo.push(Step::Mask(cover));
                        }
                        todo.push(Step::Children(group.children().iter(), frame));
                    }
                }
            }
        }
        Ok(items)
    }

    // Unwind inside out. Clip the filtered result, then apply each
    // mask, leaving opacity and blending to the enclosing group.
    fn wrappers(
        &mut self,
        group: &usvg::Group,
        frame: Frame,
        clipping: bool,
        items: &mut Items,
    ) -> Result<Vec<Cover>> {
        let mut todo = Vec::new();
        let mut mask = if clipping { None } else { group.mask() };
        while let Some(current) = mask {
            self.charge(1)?;
            let (paint, reading) = self.mask(current, frame.nested()?)?;
            todo.push(Cover(items.open(), paint, reading));
            mask = current.mask();
        }
        let mut clip = group.clip_path();
        while let Some(current) = clip {
            self.charge(1)?;
            let at = frame.nested()?.placed(current.transform());
            let paint = self.nodes(current.root(), at, true)?;
            todo.push(Cover(items.open(), paint, Reading::Alpha));
            clip = current.clip_path();
        }
        Ok(todo)
    }

    fn mask(&mut self, mask: &usvg::Mask, frame: Frame) -> Result<(Items, Reading)> {
        let reading = match (mask.kind(), mask.color_interpolation()) {
            (usvg::MaskType::Alpha, _) => Reading::Alpha,
            (usvg::MaskType::Luminance, usvg::ColorInterpolation::SRGB) => Reading::Brightness,
            (usvg::MaskType::Luminance, usvg::ColorInterpolation::LinearRGB) => Reading::Luminance,
        };
        let mut painter = Items::default();
        let open = painter.open();
        let content = self.nodes(mask.root(), frame, false)?;
        for standing in content.iter() {
            painter.copy(&standing);
        }
        let region = Mask::Outline {
            place: place(frame.transform),
            outline: rect(mask.rect()).into(),
        };
        let group = Group {
            mask: Some(region),
            ..Group::default()
        };
        painter.close(open, Place::HERE, group);
        Ok((painter, reading))
    }

    fn raster(&mut self, raster: &usvg::Image, frame: Frame, items: &mut Items) -> Result<()> {
        let bytes = match raster.kind() {
            usvg::ImageKind::PNG(bytes) => bytes,
            usvg::ImageKind::JPEG(_)
            | usvg::ImageKind::GIF(_)
            | usvg::ImageKind::WEBP(_)
            | usvg::ImageKind::SVG(_) => bail!("expected a normalized embedded PNG"),
        };
        let key = Arc::as_ptr(bytes).addr();
        let pixels = match self.cache.pixels.get(&key) {
            Some(pixels) => pixels.clone(),
            None => {
                let pixels = (self.decode_png)(bytes)?;
                self.cache.pixels.insert(key, pixels.clone());
                pixels
            }
        };
        let sampling = match raster.rendering_mode() {
            usvg::ImageRendering::OptimizeSpeed
            | usvg::ImageRendering::CrispEdges
            | usvg::ImageRendering::Pixelated => Sampling::Nearest,
            usvg::ImageRendering::Smooth => Sampling::Bilinear,
            usvg::ImageRendering::HighQuality | usvg::ImageRendering::OptimizeQuality => {
                Sampling::Bicubic
            }
        };
        image(
            items,
            frame.transform,
            pixels.into(),
            reconstruction(frame.transform, sampling),
        );
        Ok(())
    }
}

// The reference reads an unscaled, untranslated or translated image at
// its nearest pixel. In particular a one-to-one copy has no cubic blur.
fn reconstruction(transform: Transform, sampling: Sampling) -> Sampling {
    if transform.is_identity() || transform.is_translate() {
        Sampling::Nearest
    } else {
        sampling
    }
}
