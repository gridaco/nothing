use crate::{
    graphics::Raster,
    media::still::{self, Still},
};
use anyhow::{Context, Result, bail};
use ncf_image::Format;
use std::{fs, path::Path, sync::Arc};

#[cfg(test)]
mod tests;

fn read_still_raster(path: &Path) -> Result<Option<Raster>> {
    let Some(still) = Still::open(path)? else {
        return Ok(None);
    };
    Ok(Some(Raster {
        origin: [0; 2],
        size: still.size(),
        rgba: still.decode(path)?,
    }))
}

pub(crate) fn prepare_pinned(path: &Path) -> Result<Option<Arc<Raster>>> {
    Ok(read_still_raster(path)?.map(Arc::new))
}

#[cfg(any(test, feature = "host-audio"))]
pub(crate) enum PreparedImage {
    Pinned(Arc<Raster>),
    IntrinsicSize([u32; 2]),
}

#[cfg(any(test, feature = "host-audio"))]
pub(crate) fn prepare_image(path: &Path) -> Result<PreparedImage> {
    match prepare_pinned(path)? {
        Some(raster) => Ok(PreparedImage::Pinned(raster)),
        None => Ok(PreparedImage::IntrinsicSize(still::size(path)?)),
    }
}

pub(crate) fn paint_image(path: &Path) -> Result<Raster> {
    if let Some(raster) = read_still_raster(path)? {
        return Ok(raster);
    }
    let read = || {
        let bytes = fs::read(path)?;
        let format = if bytes.starts_with(&[0xff, 0xd8]) {
            Format::Jpeg
        } else {
            Format::Png
        };
        match ncf_image::decode(format, &bytes)? {
            ncf_image::Still::Raster(image) => Ok(Raster {
                origin: [0; 2],
                size: image.size,
                rgba: ncf_image::premultiply(image.rgba),
            }),
            ncf_image::Still::Svg(_) => bail!("expected a PNG or JPEG image"),
        }
    };
    read().with_context(|| format!("decode image {}", path.display()))
}
