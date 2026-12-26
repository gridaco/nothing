use crate::{Format, gif, jpeg, png, svg, webp};
use anyhow::{Context, Result, bail, ensure};
use std::io::{BufRead, Seek};

pub const MAX_DIMENSION: u32 = 8192;
pub const MAX_PIXELS: u64 = 16_777_216;
pub const MAX_FILE_BYTES: u64 = 256 << 20;

pub fn check_size([w, h]: [u32; 2]) -> Result<()> {
    ensure!(
        (1..=MAX_DIMENSION).contains(&w)
            && (1..=MAX_DIMENSION).contains(&h)
            && u64::from(w) * u64::from(h) <= MAX_PIXELS,
        "invalid image dimensions {w}x{h} (maximum {MAX_DIMENSION} per axis, {MAX_PIXELS} pixels)"
    );
    Ok(())
}

pub(crate) fn zeroed_bytes(len: usize) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(len)?;
    bytes.resize(len, 0);
    Ok(bytes)
}

/// Straight encoded sRGB. Premultiply once at the painter's working precision.
#[derive(Debug)]
pub struct Raster {
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
}

impl Raster {
    pub fn png(&self) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        let mut encoder = ::png::Encoder::new(&mut bytes, self.size[0], self.size[1]);
        encoder.set_color(::png::ColorType::Rgba);
        encoder.set_depth(::png::BitDepth::Eight);
        encoder.set_compression(::png::Compression::Fast);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&self.rgba)?;
        writer.finish()?;
        Ok(bytes)
    }
}

pub fn premultiply(mut rgba: Vec<u8>) -> Vec<u8> {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let a = u16::from(pixel[3]);
        for color in &mut pixel[..3] {
            *color = ((u16::from(*color) * a + 127) / 255) as u8;
        }
    }
    rgba
}

/// A vector stays independent of placement until the consumer knows its viewport.
pub enum Still {
    Raster(Raster),
    Svg(Box<svg::Svg>),
}

pub fn decode(format: Format, bytes: &[u8]) -> Result<Still> {
    if format == Format::Svg {
        format.check(bytes, bytes.len() as u64)?;
        Ok(Still::Svg(Box::new(svg::parse(bytes)?)))
    } else {
        decode_raster(format, bytes).map(Still::Raster)
    }
}

impl Format {
    /// Check a new snapshot before passing the bytes to a codec.
    pub fn check(self, header: &[u8], len: u64) -> Result<()> {
        ensure!(
            len <= MAX_FILE_BYTES,
            "{} exceeds 256 MiB encoded limit",
            self.name()
        );
        let matches = match self {
            Self::Png => header.starts_with(b"\x89PNG\r\n\x1a\n"),
            Self::WebP => header.starts_with(b"RIFF") && header.get(8..12) == Some(b"WEBP"),
            Self::Gif => header.starts_with(b"GIF87a") || header.starts_with(b"GIF89a"),
            Self::Jpeg => header.starts_with(b"\xff\xd8\xff"),
            Self::Svg => true, // The XML parser verifies the root. Cache keys include format.
        };
        ensure!(matches, "expected {} image", self.name());
        Ok(())
    }
}

/// The size of a PNG or JPEG image as it shows. Doesn't decode the pixels, so
/// a whole folder can be asked, and a damaged image has a size as well.
pub fn size(mut file: impl BufRead + Seek) -> Result<[u32; 2]> {
    let mut signature = [0; 2];
    file.read_exact(&mut signature)?;
    file.rewind()?;
    match signature {
        [0x89, b'P'] => png::size(file),
        [0xff, 0xd8] => jpeg::size(file),
        _ => bail!("expected a PNG or JPEG image"),
    }
}

pub(crate) fn decode_raster(format: Format, bytes: &[u8]) -> Result<Raster> {
    format.check(bytes, bytes.len() as u64)?;
    match format {
        Format::WebP => {
            let still = webp::Still::from_bytes(bytes, MAX_DIMENSION, MAX_PIXELS)?;
            Ok(Raster {
                size: still.size(),
                rgba: still.decode_straight()?,
            })
        }
        Format::Png => png::decode(bytes),
        Format::Jpeg => jpeg::decode(bytes),
        Format::Gif => gif::decode_still(bytes, MAX_PIXELS, "animated GIF is not a still image"),
        Format::Svg => anyhow::bail!("expected a raster image"),
    }
}

impl svg::Svg {
    /// A texture grid is fixed by the resource, never by the deformed vertices.
    pub fn texture_size(&self) -> Result<[u32; 2]> {
        let size = self
            .intrinsic()
            .context("mesh SVG requires intrinsic dimensions or a viewBox")?;
        viewport(size)
    }
}

fn viewport(extent: [f32; 2]) -> Result<[u32; 2]> {
    ensure!(
        extent.iter().all(|v| v.is_finite() && *v > 0.),
        "invalid SVG viewport"
    );
    let size = extent.map(|v| v.round().max(1.) as u32);
    check_size(size)?;
    Ok(size)
}
