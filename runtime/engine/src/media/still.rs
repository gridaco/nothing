//! Engine-owned still readers return premultiplied sRGB RGBA8 at the coded size.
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
pub(crate) fn size(path: &Path) -> Result<[u32; 2]> {
    if let Some(still) = Still::open(path)? {
        return Ok(still.size());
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

pub(crate) enum Still {
    WebP(webp::Still),
    Gif { size: [u32; 2], rgba: Vec<u8> },
}

impl Still {
    pub(crate) fn open(path: &Path) -> Result<Option<Self>> {
        let Some(source) = ImageFile::open(path)? else {
            return Ok(None);
        };
        let still = match source.format {
            ImageFormat::WebP => webp::Still::open(source).map(Self::WebP),
            ImageFormat::Gif => source
                .into_bytes()
                .and_then(gif::decode_still)
                .map(|(size, rgba)| Self::Gif { size, rgba }),
        };
        still
            .map(Some)
            .with_context(|| format!("open still image {}", path.display()))
    }

    pub(crate) fn size(&self) -> [u32; 2] {
        match self {
            Self::WebP(still) => still.size(),
            Self::Gif { size, .. } => *size,
        }
    }

    pub(crate) fn decode(self, path: &Path) -> Result<Vec<u8>> {
        match self {
            Self::WebP(still) => still.decode(path),
            Self::Gif { rgba, .. } => Ok(rgba),
        }
    }
}
