//! Image paints and meshes share the same immutable asset revision. The
//! weak index only reuses live, byte-identical snapshots across edits.
use crate::{media::probe::check_regular_file, zeroed_bytes};
use anyhow::{Context, Result, ensure};
use ncf_image::{Format, Raster, Still, svg::Svg};
use skia_safe::{
    AlphaType, ColorSpace, ColorType, Data, FilterMode, Image, ImageInfo, Matrix, Rect,
    SamplingOptions, Shader, TileMode, images,
};
use std::{
    fs::File,
    hash::{Hash, Hasher},
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, Weak},
};

pub(in crate::render::ncf) struct StillImage {
    artwork: Arc<Artwork>,
    _source: Option<Arc<Source>>,
}

enum Artwork {
    Pixels(Pixels),
    Vector {
        svg: Box<Svg>,
        // Retain one fixed mesh grid and at most one fitted paint size.
        texture: Mutex<Option<Pixels>>,
        cover: Mutex<Option<([f32; 2], Pixels)>>,
    },
}

#[derive(Clone)]
struct Pixels {
    size: [u32; 2],
    accepted: Data,
    image: Image,
}

impl Pixels {
    fn info(size: [u32; 2]) -> ImageInfo {
        ImageInfo::new(
            (size[0] as i32, size[1] as i32),
            ColorType::RGBA8888,
            AlphaType::Premul,
            ColorSpace::new_srgb(),
        )
    }

    fn new(size: [u32; 2], rgba: Vec<u8>) -> Result<Self> {
        let info = Self::info(size);
        // Equality and Skia share the immutable decoded allocation.
        let accepted = Data::new_with_owner(rgba);
        let image = images::raster_from_data(&info, accepted.clone(), info.min_row_bytes())
            .context("create NCF image paint")?;
        Ok(Self {
            size,
            accepted,
            image,
        })
    }

    fn raster(raster: Raster) -> Result<Self> {
        Self::new(raster.size, ncf_image::premultiply(raster.rgba))
    }

    fn shader(&self, matrix: Option<&Matrix>) -> Result<Shader> {
        self.image
            .to_shader(
                (TileMode::Clamp, TileMode::Clamp),
                SamplingOptions::from(FilterMode::Linear),
                matrix,
            )
            .context("create NCF image shader")
    }
}

fn sample(svg: &Svg, size: [u32; 2], cache: &Mutex<Option<Pixels>>) -> Result<Pixels> {
    let mut slot = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(pixels) = slot.as_ref().filter(|p| p.size == size) {
        return Ok(pixels.clone());
    }
    let pixels = Pixels::raster(svg.rasterize(size)?)?;
    *slot = Some(pixels.clone());
    Ok(pixels)
}

impl StillImage {
    pub(in crate::render::ncf) fn open_mesh(path: &Path) -> Result<Self> {
        let picture = Self::open(path)?;
        // Refuse an ambiguous grid at the declaring mesh, even if it is hidden.
        picture
            .texture()
            .with_context(|| format!("read mesh texture {}", path.display()))?;
        Ok(picture)
    }

    pub(in crate::render::ncf) fn open(path: &Path) -> Result<Self> {
        let format = Format::for_path(path).context("expected a still image")?;
        open(path, format).with_context(|| format!("invalid {} {:?}", format.name(), path))
    }

    fn texture(&self) -> Result<Pixels> {
        match self.artwork.as_ref() {
            Artwork::Pixels(pixels) => Ok(pixels.clone()),
            Artwork::Vector { svg, texture, .. } => sample(svg, svg.texture_size()?, texture),
        }
    }

    pub(super) fn cover(&self, bounds: Rect, density: f32) -> Result<Shader> {
        let extent = [bounds.width(), bounds.height()];
        let (pixels, sx, sy) = match self.artwork.as_ref() {
            Artwork::Pixels(pixels) => {
                let [w, h] = pixels.size.map(|n| n as f32);
                let scale = (extent[0] / w).max(extent[1] / h);
                (pixels.clone(), scale, scale)
            }
            Artwork::Vector { svg, cover, .. } => {
                let size = Svg::sample_size(extent, density)?;
                let mut slot = cover.lock().unwrap_or_else(|e| e.into_inner());
                let pixels = if let Some((_, pixels)) = slot
                    .as_ref()
                    .filter(|(bounds, p)| *bounds == extent && p.size == size)
                {
                    pixels.clone()
                } else {
                    let pixels = Pixels::raster(svg.cover(extent, density)?)?;
                    *slot = Some((extent, pixels.clone()));
                    pixels
                };
                // The SVG has already been centered and cropped. Only map
                // its integer sampling surface back to the exact paint bounds.
                (
                    pixels,
                    extent[0] / size[0] as f32,
                    extent[1] / size[1] as f32,
                )
            }
        };
        let x = bounds.left + (extent[0] - pixels.size[0] as f32 * sx) / 2.;
        let y = bounds.top + (extent[1] - pixels.size[1] as f32 * sy) / 2.;
        pixels.shader(Some(&Matrix::scale_translate((sx, sy), (x, y))))
    }

    pub(in crate::render::ncf) fn shader(&self, matrix: Option<&Matrix>) -> Result<Shader> {
        self.texture()?.shader(matrix)
    }
}

impl PartialEq for StillImage {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.artwork, &other.artwork)
            || match (self.artwork.as_ref(), other.artwork.as_ref()) {
                (Artwork::Pixels(a), Artwork::Pixels(b)) => {
                    a.size == b.size && a.accepted == b.accepted
                }
                (Artwork::Vector { svg: a, .. }, Artwork::Vector { svg: b, .. }) => {
                    a.source() == b.source()
                }
                _ => false,
            }
    }
}

impl Eq for StillImage {}

impl Hash for StillImage {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self.artwork.as_ref() {
            Artwork::Pixels(pixels) => {
                pixels.size.hash(state);
                pixels.accepted.as_bytes().hash(state);
            }
            Artwork::Vector { svg, .. } => svg.source().hash(state),
        }
    }
}

const MAX_SOURCES: usize = 1024;
const ENCODED_BUDGET: usize = 256 << 20;
static SOURCES: Mutex<Vec<Weak<Source>>> = Mutex::new(Vec::new());

struct Source {
    path: PathBuf,
    encoded: Data,
    artwork: Mutex<Option<Arc<Artwork>>>,
    format: Format,
}

fn share(path: PathBuf, format: Format, encoded: &Data) -> Option<Arc<Source>> {
    let mut sources = SOURCES.lock().unwrap_or_else(|e| e.into_inner());
    let mut bytes = 0;
    let mut found = None;
    sources.retain(|weak| {
        let Some(source) = weak.upgrade() else {
            return false;
        };
        bytes += source.encoded.len();
        if source.format == format && source.path == path && source.encoded == *encoded {
            found = Some(source);
        }
        true
    });
    if found.is_some() {
        return found;
    }
    // The budget limits retention for reuse, not the size of a valid PNG.
    if sources.len() >= MAX_SOURCES || encoded.len() > ENCODED_BUDGET - bytes {
        return None;
    }
    let source = Arc::new(Source {
        path,
        encoded: encoded.clone(),
        artwork: Mutex::new(None),
        format,
    });
    sources.push(Arc::downgrade(&source));
    Some(source)
}

fn decode(format: Format, bytes: &[u8]) -> Result<Arc<Artwork>> {
    Ok(Arc::new(match ncf_image::decode(format, bytes)? {
        Still::Raster(raster) => Artwork::Pixels(Pixels::raster(raster)?),
        Still::Svg(svg) => Artwork::Vector {
            svg,
            texture: Mutex::default(),
            cover: Mutex::default(),
        },
    }))
}

fn open(path: &Path, format: Format) -> Result<StillImage> {
    // A symlink target may be extensionless. Use the authored suffix above.
    let path = path.canonicalize()?;
    check_regular_file(&path)?;
    let mut file = File::open(&path)?;
    let len = file.metadata()?.len();
    ensure!(
        len <= ncf_image::MAX_FILE_BYTES,
        "{} exceeds 256 MiB encoded limit",
        format.name()
    );
    let mut bytes = zeroed_bytes(usize::try_from(len)?)?;
    file.read_exact(&mut bytes)?;
    ensure!(
        file.read(&mut [0])? == 0,
        "image changed size while reading"
    );
    let encoded = Data::new_with_owner(bytes);
    let source = share(path, format, &encoded);
    let artwork = if let Some(entry) = &source {
        // Different files decode concurrently. Two simultaneous opens of
        // one revision wait only for that image's first successful decode.
        let mut slot = entry.artwork.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(artwork) = slot.as_ref() {
            artwork.clone()
        } else {
            let artwork = decode(format, entry.encoded.as_bytes())?;
            *slot = Some(artwork.clone());
            artwork
        }
    } else {
        decode(format, encoded.as_bytes())?
    };
    Ok(StillImage {
        artwork,
        _source: source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn texture(size: [u32; 2], color: png::ColorType, values: &[u8]) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, size[0], size[1]);
        encoder.set_color(color);
        encoder.set_compression(png::Compression::NoCompression);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(values)?;
        writer.finish()?;
        Ok(bytes)
    }

    #[test]
    fn decoded_channels_match_skia_and_share_one_pixel_allocation() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("texture.png");
        let mut rgba = Vec::new();
        for alpha in 0..=255u8 {
            for c in 0..=255u8 {
                rgba.extend([c, 255 - c, 27, alpha]);
            }
        }
        for bytes in [
            texture([256, 256], png::ColorType::Rgba, &rgba)?,
            texture([2, 1], png::ColorType::Rgb, &[125, 0, 250, 27, 81, 160])?,
            texture([2, 1], png::ColorType::Grayscale, &[92, 224])?,
        ] {
            fs::write(&file, bytes)?;
            let mesh = StillImage::open_mesh(&file)?;
            let ordinary = StillImage::open(&file)?;
            assert!(mesh == ordinary);
            assert!(Arc::ptr_eq(&mesh.artwork, &ordinary.artwork));
            let texture = mesh.texture()?;
            let skia = crate::render::image::paint_image(&file)?;
            assert_eq!(texture.accepted.as_bytes(), skia.rgba);
            let pixels = texture.image.peek_pixels().context("peek at mesh")?;
            assert_eq!(
                pixels.bytes().unwrap().as_ptr(),
                mesh.texture()?.accepted.as_ptr()
            );
        }
        Ok(())
    }

    #[test]
    fn revisions_reuse_exact_bytes_including_after_a_same_size_replacement() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("texture.png");
        let red = texture([1, 1], png::ColorType::Rgba, &[255, 0, 0, 255])?;
        let blue = texture([1, 1], png::ColorType::Rgba, &[0, 0, 255, 255])?;
        assert_eq!(red.len(), blue.len());
        fs::write(&file, &red)?;
        let original = StillImage::open_mesh(&file)?;
        let owner = Arc::downgrade(original._source.as_ref().unwrap());
        fs::write(&file, blue)?;
        let replacement = StillImage::open_mesh(&file)?;
        assert_eq!(replacement.texture()?.accepted.as_bytes(), [0, 0, 255, 255]);
        assert_eq!(original.texture()?.accepted.as_bytes(), [255, 0, 0, 255]);
        fs::write(&file, red)?;
        fs::create_dir(dir.path().join("nested"))?;
        let undo = StillImage::open_mesh(&dir.path().join("nested/../texture.png"))?;
        assert_eq!(
            original.texture()?.image.unique_id(),
            undo.texture()?.image.unique_id()
        );
        drop(original);
        assert!(owner.upgrade().is_some());
        drop(undo);
        assert!(owner.upgrade().is_none());
        Ok(())
    }

    #[test]
    fn vector_cache_keeps_texture_and_fit_independent_across_replacements() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("mark.svg");
        let red =
            r#"<svg viewBox="10 5 4 2"><rect x="10" y="5" width="4" height="2" fill="red"/></svg>"#;
        fs::write(&path, red)?;
        let mesh = StillImage::open_mesh(&path)?;
        let paint = StillImage::open(&path)?;
        assert!(Arc::ptr_eq(&mesh.artwork, &paint.artwork));
        let texture = mesh.texture()?;
        let bounds = Rect::from_xywh(0., 0., 8., 8.);
        let current = || {
            let Artwork::Vector { cover, .. } = paint.artwork.as_ref() else {
                panic!("expected SVG")
            };
            cover.lock().unwrap().as_ref().unwrap().1.clone()
        };
        paint.cover(bounds, 2.)?;
        let first = current();
        assert_eq!(first.size, [16, 16]);
        paint.cover(bounds, 2.)?;
        assert_eq!(first.image.unique_id(), current().image.unique_id());
        paint.cover(bounds, 3.)?;
        assert_eq!(current().size, [24, 24]);
        assert_eq!(texture.size, [4, 2]);
        assert_eq!(mesh.texture()?.image.unique_id(), texture.image.unique_id());
        fs::write(&path, red.replace("red", "blue"))?;
        let replacement = StillImage::open_mesh(&path)?;
        assert!(replacement != mesh);
        assert_eq!(
            &replacement.texture()?.accepted.as_bytes()[..4],
            &[0, 0, 255, 255]
        );
        fs::write(&path, "<svg/>")?;
        assert!(StillImage::open_mesh(&path).is_err());
        fs::write(&path, red)?;
        assert!(Arc::ptr_eq(
            &mesh.artwork,
            &StillImage::open(&path)?.artwork
        ));
        assert_eq!(&texture.accepted.as_bytes()[..4], &[255, 0, 0, 255]);
        Ok(())
    }

    #[test]
    fn simultaneous_opens_share_the_live_image() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("texture.png");
        fs::write(&file, texture([1, 1], png::ColorType::Rgb, &[2, 4, 6])?)?;
        let (a, b) = std::thread::scope(|scope| {
            let a = scope.spawn(|| StillImage::open_mesh(&file));
            let b = scope.spawn(|| StillImage::open_mesh(&file));
            (a.join().unwrap(), b.join().unwrap())
        });
        assert_eq!(
            a?.texture()?.image.unique_id(),
            b?.texture()?.image.unique_id()
        );
        Ok(())
    }

    #[test]
    fn invalid_replacements_cannot_reuse_the_accepted_texture() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("texture.png");
        let bytes = texture([1, 1], png::ColorType::Rgb, &[2, 4, 6])?;
        fs::write(&file, &bytes)?;
        let original = StillImage::open_mesh(&file)?;
        for invalid in [&bytes[..bytes.len() - 12], b"GIF89a"] {
            fs::write(&file, invalid)?;
            assert!(StillImage::open_mesh(&file).is_err());
        }
        assert_eq!(original.texture()?.accepted.as_bytes(), [2, 4, 6, 255]);
        Ok(())
    }
}

#[cfg(test)]
mod webp_tests;

#[cfg(all(test, not(debug_assertions)))]
mod measure;
