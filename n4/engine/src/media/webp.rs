//! Use the same still decoder for file-backed media and frozen mesh snapshots.
//! Animated media retains its own display clock and disposal semantics.
use super::image_file::ImageFile;
use crate::MAX_SURFACE_DIMENSION;
use anyhow::{Context, Result, ensure};
use std::{fs::File, io::Seek, path::Path};

mod animation;
pub(super) use animation::Animation;
use codec::{MAX_ICC_BYTES, apply_profile, lossy_plane_size, srgb_transform};
use ncf_image::webp as codec;

const MAX_PIXELS: u64 = (MAX_SURFACE_DIMENSION as u64).pow(2);

fn check_dimensions(width: u32, height: u32) -> Result<()> {
    ensure!(
        [width, height]
            .into_iter()
            .all(|n| (1..=MAX_SURFACE_DIMENSION).contains(&n)),
        "invalid WebP dimensions {width}x{height} (maximum {MAX_SURFACE_DIMENSION} per axis)"
    );
    Ok(())
}

pub(crate) struct Still(codec::Still<File>);

impl Still {
    pub(crate) fn open(source: ImageFile) -> Result<Self> {
        let (mut reader, end) = source.into_parts();
        reader.rewind()?;
        codec::Still::from_reader(
            reader.into_inner(),
            end,
            MAX_SURFACE_DIMENSION,
            MAX_PIXELS,
            "animated WebP requires a <video> layer",
        )
        .map(Self)
    }

    pub(crate) fn size(&self) -> [u32; 2] {
        self.0.size()
    }

    pub(crate) fn decode(self, path: &Path) -> Result<Vec<u8>> {
        self.0
            .decode_straight()
            .map(ncf_image::premultiply)
            .with_context(|| format!("decode WebP {}", path.display()))
    }
}
