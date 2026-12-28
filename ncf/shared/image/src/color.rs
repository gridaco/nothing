//! Raster normalization. Always operate on straight samples. Premultiplication
//! and filtering belong to the painter and must follow color conversion.
use crate::{Raster, zeroed_bytes};
use anyhow::{Context, Result, ensure};
use image::{DynamicImage, RgbaImage, metadata::Orientation};
use moxcms::{
    ColorProfile, DataColorSpace, Layout, RenderingIntent, Transform8BitExecutor, TransformOptions,
};

pub const MAX_ICC_BYTES: usize = 4 * 1024 * 1024;

pub(crate) fn icc(bytes: &[u8], gray: bool) -> Result<ColorProfile> {
    ensure!(bytes.len() <= MAX_ICC_BYTES, "ICC profile exceeds 4 MiB");
    let profile = ColorProfile::new_from_slice(bytes).context("invalid image ICC profile")?;
    ensure!(
        gray || profile.color_space != DataColorSpace::Gray,
        "gray ICC profile requires a grayscale image"
    );
    Ok(profile)
}

/// Expand an RGB or gray decode backwards inside the final RGBA allocation.
/// RGBA8, including painted artwork with transparent pixels, needs no copy.
pub(crate) fn expand(rgba: &mut [u8], channels: usize) {
    if channels == 4 {
        return;
    }
    for i in (0..rgba.len() / 4).rev() {
        let src = i * channels;
        let g = rgba[src];
        let pixel = match channels {
            1 => [g, g, g, 255],
            2 => [g, g, g, rgba[src + 1]],
            3 => [g, rgba[src + 1], rgba[src + 2], 255],
            _ => unreachable!("validated color type"),
        };
        rgba[4 * i..4 * i + 4].copy_from_slice(&pixel);
    }
}

/// Transform one row at a time. The caller's alpha is independent of the
/// color space and must survive rounding, including under zero coverage.
pub fn apply_profile(
    transform: &Transform8BitExecutor,
    channels: usize,
    width: usize,
    pixels: &mut [u8],
) -> Result<()> {
    ensure!(matches!(channels, 3 | 4), "expected RGB or RGBA samples");
    let stride = width
        .checked_mul(channels)
        .context("ICC row size overflow")?;
    ensure!(
        stride > 0 && pixels.len().is_multiple_of(stride),
        "invalid ICC row size"
    );
    let mut output = zeroed_bytes(stride)?;
    for row in pixels.chunks_exact_mut(output.len()) {
        transform
            .transform(row, &mut output)
            .context("convert image color to sRGB")?;
        for (dst, src) in row
            .chunks_exact_mut(channels)
            .zip(output.chunks_exact(channels))
        {
            dst[..3].copy_from_slice(&src[..3]);
        }
    }
    Ok(())
}

fn convert(raster: &mut Raster, profile: ColorProfile) -> Result<()> {
    let options = TransformOptions {
        rendering_intent: RenderingIntent::RelativeColorimetric,
        ..Default::default()
    };
    let srgb = ColorProfile::new_srgb();
    let width = raster.size[0] as usize;
    match profile.color_space {
        DataColorSpace::Rgb => {
            let transform =
                profile.create_transform_8bit(Layout::Rgba, &srgb, Layout::Rgba, options)?;
            apply_profile(&*transform, 4, width, &mut raster.rgba)
        }
        DataColorSpace::Gray => {
            let transform =
                profile.create_transform_8bit(Layout::Gray, &srgb, Layout::Rgb, options)?;
            let mut gray = zeroed_bytes(width)?;
            let mut rgb = zeroed_bytes(width * 3)?;
            for row in raster.rgba.chunks_exact_mut(width * 4) {
                let (pixels, _) = row.as_chunks_mut::<4>();
                for (sample, pixel) in gray.iter_mut().zip(pixels.iter()) {
                    *sample = pixel[0];
                }
                transform.transform(&gray, &mut rgb)?;
                for (dst, src) in pixels.iter_mut().zip(rgb.as_chunks::<3>().0) {
                    dst[..3].copy_from_slice(src);
                }
            }
            Ok(())
        }
        _ => anyhow::bail!("unsupported image ICC color space"),
    }
}

/// The size of an image that shows upright.
pub(crate) fn upright([width, height]: [u32; 2], exif: Option<&[u8]>) -> [u32; 2] {
    match exif.and_then(Orientation::from_exif_chunk) {
        Some(
            Orientation::Rotate90
            | Orientation::Rotate270
            | Orientation::Rotate90FlipH
            | Orientation::Rotate270FlipH,
        ) => [height, width],
        _ => [width, height],
    }
}

/// EXIF orientation defines both the texture coordinate space and the
/// intrinsic image aspect ratio. Leave encoded WebP coordinates unchanged.
pub(crate) fn finish(
    mut raster: Raster,
    profile: Option<ColorProfile>,
    exif: Option<&[u8]>,
) -> Result<Raster> {
    if let Some(profile) = profile {
        convert(&mut raster, profile)?;
    }
    let Some(orientation) = exif.and_then(Orientation::from_exif_chunk) else {
        return Ok(raster);
    };
    if orientation == Orientation::NoTransforms {
        return Ok(raster);
    }
    let [w, h] = raster.size;
    let pixels = RgbaImage::from_raw(w, h, raster.rgba).context("invalid image stride")?;
    let mut image = DynamicImage::ImageRgba8(pixels);
    image.apply_orientation(orientation);
    Ok(Raster {
        size: [image.width(), image.height()],
        rgba: image.into_bytes(),
    })
}
