//! An edit may change the keys but leave the hundreds of textures intact.
//! Share only live, byte-identical snapshots. Never keep a mapping of an
//! editable file as evidence of the bytes a previous revision accepted.
use super::{Picture, Pixels};
use crate::{MAX_SURFACE_DIMENSION, media::probe::check_regular_file, zeroed_bytes};
use anyhow::{Context, Result, ensure};
use skia_safe::{Data, Image, image::CachingHint};
use std::{
    fs::File,
    io::{BufRead, BufReader, Cursor, Read},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, Weak},
};

const MAX_SOURCES: usize = 1024;
const ENCODED_BUDGET: usize = 256 << 20;
static SOURCES: Mutex<Vec<Weak<Source>>> = Mutex::new(Vec::new());

pub(super) struct Source {
    path: PathBuf,
    encoded: Data,
    pixels: Mutex<Option<Pixels>>,
}

fn share(path: PathBuf, encoded: &Data) -> Option<Arc<Source>> {
    let mut sources = SOURCES.lock().unwrap_or_else(|e| e.into_inner());
    let mut bytes = 0;
    let mut found = None;
    sources.retain(|weak| {
        let Some(source) = weak.upgrade() else {
            return false;
        };
        bytes += source.encoded.len();
        if source.path == path && source.encoded == *encoded {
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
        pixels: Mutex::new(None),
    });
    sources.push(Arc::downgrade(&source));
    Some(source)
}

pub(super) fn open(path: &Path) -> Result<Picture> {
    let path = path.canonicalize()?;
    check_regular_file(&path)?;
    let mut file = BufReader::new(File::open(&path)?);
    ensure!(
        file.fill_buf()?.starts_with(b"\x89PNG\r\n\x1a\n"),
        "a mesh paints a PNG"
    );
    let len = usize::try_from(file.get_ref().metadata()?.len())?;
    if len > ENCODED_BUDGET {
        // Like ordinary image paints, decode large sources from a transient
        // file mapping. Neither the mapping nor its contents enter the index.
        let mapped = Data::from_filename(&path).context("map mesh PNG")?;
        return Ok(Picture {
            pixels: decode(&mapped)?,
            _source: None,
        });
    }
    let mut bytes = zeroed_bytes(len)?;
    file.read_exact(&mut bytes)?;
    ensure!(
        file.read(&mut [0])? == 0,
        "mesh image changed size while reading"
    );
    let encoded = Data::new_with_owner(bytes);
    let source = share(path, &encoded);
    let pixels = if let Some(entry) = &source {
        // Decode unrelated textures concurrently. Two projects opening the
        // same bytes wait only for that image's first successful decode.
        let mut pixels = entry.pixels.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(pixels) = pixels.as_ref() {
            pixels.clone()
        } else {
            let decoded = decode(&entry.encoded)?;
            *pixels = Some(decoded.clone());
            decoded
        }
    } else {
        decode(&encoded)?
    };
    Ok(Picture {
        pixels,
        _source: source,
    })
}

fn decode(encoded: &Data) -> Result<Pixels> {
    let mut decoder = png::Decoder::new(Cursor::new(encoded.as_bytes()));
    decoder.set_ignore_text_chunk(true);
    decoder.ignore_checksums(false);
    let header = decoder.read_header_info()?;
    let size = [header.width, header.height];
    ensure!(
        size.iter().all(|n| (1..=MAX_SURFACE_DIMENSION).contains(n)),
        "invalid image dimensions"
    );
    let mut reader = decoder.read_info()?;
    let info = reader.info();
    // Plain 8-bit channels can go straight into Skia's final allocation.
    // Let the existing color-managed reader handle profiles, orientation,
    // palette transparency, higher precision and APNG default frames.
    if info.bit_depth != png::BitDepth::Eight
        || !matches!(info.color_type, png::ColorType::Rgba | png::ColorType::Rgb)
        || info.trns.is_some()
        || info.source_gamma.is_some()
        || info.source_chromaticities.is_some()
        || info.icc_profile.is_some()
        || info.coding_independent_code_points.is_some()
        || info.exif_metadata.is_some()
        || info.animation_control.is_some()
    {
        reader.finish()?;
        let image = Image::from_encoded(encoded.clone()).context("decode mesh PNG")?;
        let size = [image.width() as u32, image.height() as u32];
        let info = Pixels::info(size);
        let mut rgba = zeroed_bytes(info.compute_min_byte_size())?;
        ensure!(
            image.read_pixels(
                &info,
                &mut rgba,
                info.min_row_bytes(),
                (0, 0),
                CachingHint::Disallow
            ),
            "read mesh PNG pixels"
        );
        return Pixels::new(size, rgba);
    }
    let mut rgba = zeroed_bytes(Pixels::info(size).compute_min_byte_size())?;
    let frame = reader.next_frame(&mut rgba)?;
    reader.finish()?;
    if frame.color_type == png::ColorType::Rgba {
        for pixel in rgba.as_chunks_mut::<4>().0 {
            let alpha = u16::from(pixel[3]);
            for c in &mut pixel[..3] {
                *c = ((u16::from(*c) * alpha + 127) / 255) as u8;
            }
        }
    } else {
        for i in (0..rgba.len() / 4).rev() {
            rgba.copy_within(i * 3..i * 3 + 3, i * 4);
            rgba[i * 4 + 3] = 255;
        }
    }
    Pixels::new(size, rgba)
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
            let mesh = Picture::open_mesh(&file)?;
            let ordinary = Picture::open(&file)?;
            assert!(mesh == ordinary);
            let pixels = mesh.pixels.image.peek_pixels().context("peek at mesh")?;
            assert_eq!(
                pixels.bytes().unwrap().as_ptr(),
                mesh.pixels.accepted.as_ptr()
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
        let original = Picture::open_mesh(&file)?;
        let owner = Arc::downgrade(original._source.as_ref().unwrap());
        fs::write(&file, blue)?;
        let replacement = Picture::open_mesh(&file)?;
        assert_eq!(replacement.pixels.accepted.as_bytes(), [0, 0, 255, 255]);
        assert_eq!(original.pixels.accepted.as_bytes(), [255, 0, 0, 255]);
        fs::write(&file, red)?;
        fs::create_dir(dir.path().join("nested"))?;
        let undo = Picture::open_mesh(&dir.path().join("nested/../texture.png"))?;
        assert_eq!(
            original.pixels.image.unique_id(),
            undo.pixels.image.unique_id()
        );
        drop(original);
        assert!(owner.upgrade().is_some());
        drop(undo);
        assert!(owner.upgrade().is_none());
        Ok(())
    }

    #[test]
    fn simultaneous_opens_share_the_live_image() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("texture.png");
        fs::write(&file, texture([1, 1], png::ColorType::Rgb, &[2, 4, 6])?)?;
        let (a, b) = std::thread::scope(|scope| {
            let a = scope.spawn(|| Picture::open_mesh(&file));
            let b = scope.spawn(|| Picture::open_mesh(&file));
            (a.join().unwrap(), b.join().unwrap())
        });
        assert_eq!(a?.pixels.image.unique_id(), b?.pixels.image.unique_id());
        Ok(())
    }

    #[test]
    fn invalid_replacements_cannot_reuse_the_accepted_texture() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("texture.png");
        let bytes = texture([1, 1], png::ColorType::Rgb, &[2, 4, 6])?;
        fs::write(&file, &bytes)?;
        let original = Picture::open_mesh(&file)?;
        for invalid in [&bytes[..bytes.len() - 12], b"GIF89a"] {
            fs::write(&file, invalid)?;
            assert!(Picture::open_mesh(&file).is_err());
        }
        assert_eq!(original.pixels.accepted.as_bytes(), [2, 4, 6, 255]);
        Ok(())
    }
}
