//! How large a still image is. Scenes read its colors themselves.
use super::{
    gif,
    image_file::{ImageFile, ImageFormat},
    webp,
};
use crate::MAX_SURFACE_DIMENSION;
use anyhow::{Context, Result, ensure};
use std::{fs::File, io::BufReader, path::Path};

/// How large an image file is when a scene shows it. A PNG or a JPEG isn't
/// decoded for that. It can still turn out that a scene refuses it.
pub(super) fn size(path: &Path) -> Result<[u32; 2]> {
    if let Some(size) = single_image_size(path)? {
        return Ok(size);
    }
    let read = || ncf_image::size(BufReader::new(File::open(path)?));
    let size = read().with_context(|| format!("read image {}", path.display()))?;
    ensure!(
        size.iter()
            .all(|side| (1..=MAX_SURFACE_DIMENSION).contains(side)),
        "invalid image dimensions"
    );
    Ok(size)
}

/// The size of a WebP or a GIF that holds a single image. One that holds
/// several is refused, and any other kind of file has none.
pub(super) fn single_image_size(path: &Path) -> Result<Option<[u32; 2]>> {
    let Some(file) = ImageFile::open(path)? else {
        return Ok(None);
    };
    let size = match file.format {
        ImageFormat::WebP => webp::still_size(file),
        ImageFormat::Gif => file.into_bytes().and_then(|bytes| gif::still_size(&bytes)),
    };
    size.map(Some)
        .with_context(|| format!("open still image {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_file_is_what_its_bytes_say_and_not_its_ending() -> Result<()> {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/images");
        let folder = tempfile::tempdir()?;
        let file = folder.path().join("sticker.bin");
        for (name, single) in [
            ("webp/decal.generated.webp", Some([24, 16])),
            ("webp/decal.generated.png", None),
        ] {
            fs::copy(fixtures.join(name), &file)?;
            assert_eq!(size(&file)?, [24, 16]);
            assert_eq!(single_image_size(&file)?, single);
        }

        let gif = fs::read(fixtures.join("gif/restore.generated.gif"))?;
        fs::write(&file, &gif)?;
        let message = format!("{:#}", size(&file).unwrap_err());
        assert!(
            message.contains("sticker.bin") && message.contains("<video>"),
            "{message}"
        );
        // Without its other images it is a still, also if it says that it loops.
        let controls = gif.windows(3).enumerate();
        let mut controls = controls.filter(|(_, block)| *block == b"\x21\xf9\x04");
        let (second, _) = controls.nth(1).context("the second image")?;
        fs::write(&file, [&gif[..second], b";"].concat())?;
        assert_eq!(size(&file)?, [8, 4]);

        // No side is longer than what the graphics card takes.
        let mut wide = fs::read(fixtures.join("webp/decal.generated.webp"))?;
        let shape = u32::from_le_bytes(wide[21..25].try_into()?);
        wide[21..25].copy_from_slice(&((shape & !0x3fff) | 8192).to_le_bytes());
        fs::write(&file, wide)?;
        assert!(size(&file).is_err());
        Ok(())
    }
}
