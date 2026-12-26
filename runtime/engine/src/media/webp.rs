//! WebP files as footage, with their own display clock and disposal, and how
//! large one is that holds a single image.
use super::image_file::ImageFile;
use crate::MAX_SURFACE_DIMENSION;
use anyhow::{Result, ensure};
use std::io::Seek;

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

/// The size of a WebP that holds a single image.
pub(super) fn still_size(file: ImageFile) -> Result<[u32; 2]> {
    let (mut reader, end) = file.into_parts();
    reader.rewind()?;
    let still = codec::Still::from_reader(
        reader.into_inner(),
        end,
        MAX_SURFACE_DIMENSION,
        MAX_PIXELS,
        "animated WebP requires a <video> in a scene",
    )?;
    Ok(still.size())
}
