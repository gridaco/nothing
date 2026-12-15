//! GIF owns indexed-image decoding and reconstruction of the logical screen.
//! Workers receive an accepted byte snapshot and return complete straight RGBA8 canvases.
use super::animation::{Codec, DecodeCursor};
use anyhow::{Context, Result, ensure};
#[cfg(test)]
use gif::DisposalMethod;
use gif::Repeat;
use ncf_image::gif::CanvasDecoder;
use std::{borrow::Cow, io::Cursor, sync::Arc};

const DEFAULT_HOLD_MS: u32 = 100;
const MAX_PIXELS: u64 = (crate::MAX_SURFACE_DIMENSION as u64).pow(2);

pub(crate) struct Animation {
    bytes: Box<[u8]>,
    size: [u32; 2],
    holds_ms: Vec<u32>,
    cursor_bytes: usize,
    #[allow(dead_code)] // The authored placement uses one pass regardless of source metadata.
    repeat: Repeat,
}

impl Animation {
    pub(crate) fn parse(bytes: Box<[u8]>) -> Result<Arc<Self>> {
        let mut stream = CanvasDecoder::new(bytes.as_ref(), MAX_PIXELS)?;
        let mut holds_ms = Vec::new();
        while let Some(delay) = stream.advance()? {
            holds_ms.push(match delay {
                0 => DEFAULT_HOLD_MS,
                centiseconds => u32::from(centiseconds) * 10,
            });
        }
        ensure!(!holds_ms.is_empty(), "GIF contains no images");
        ensure!(
            holds_ms.len() > 1,
            "single-image GIF requires an <image> layer"
        );
        let size = stream.size();
        let cursor_bytes = stream.retained_bytes();
        let repeat = stream.repeat();
        stream.finish()?;
        Ok(Arc::new(Self {
            bytes,
            size,
            holds_ms,
            cursor_bytes,
            repeat,
        }))
    }
}

impl Codec for Animation {
    fn size(&self) -> [u32; 2] {
        self.size
    }

    fn durations(&self) -> &[u32] {
        &self.holds_ms
    }

    fn encoded_bytes(&self) -> &[u8] {
        &self.bytes
    }

    fn cursor_bytes(&self) -> usize {
        self.cursor_bytes
    }

    fn new_cursor(self: Arc<Self>) -> Result<Box<dyn DecodeCursor>> {
        Ok(Box::new(AnimationCursor::new(self)?))
    }
}

/// Single-image GIF uses the identical canvas rules. Its transparent pixels are
/// transparent black, so the binary alpha is also valid for premultiplied stills.
pub(crate) fn decode_still(bytes: Box<[u8]>) -> Result<([u32; 2], Vec<u8>)> {
    let raster =
        ncf_image::gif::decode_still(&bytes, MAX_PIXELS, "animated GIF requires a <video> layer")?;
    Ok((raster.size, raster.rgba))
}

// Give std::io::Cursor a shared, seekable view of the revision without copying its payload.
#[derive(Clone)]
struct SourceBytes(Arc<Animation>);

impl AsRef<[u8]> for SourceBytes {
    fn as_ref(&self) -> &[u8] {
        &self.0.bytes
    }
}

struct AnimationCursor {
    source: SourceBytes,
    stream: CanvasDecoder<Cursor<SourceBytes>>,
    #[cfg(test)]
    decoded: u64,
}

impl AnimationCursor {
    fn new(animation: Arc<Animation>) -> Result<Self> {
        let source = SourceBytes(animation);
        let stream = CanvasDecoder::new(Cursor::new(source.clone()), MAX_PIXELS)?;
        Ok(Self {
            source,
            stream,
            #[cfg(test)]
            decoded: 0,
        })
    }
}

impl DecodeCursor for AnimationCursor {
    fn canvas(&mut self, ordinal: u32) -> Result<Cow<'_, [u8]>> {
        ensure!(
            (ordinal as usize) < self.source.0.holds_ms.len(),
            "GIF frame ordinal out of range"
        );
        if ordinal < self.stream.next_ordinal() {
            self.stream.rewind(Cursor::new(self.source.clone()))?;
        }
        while self.stream.next_ordinal() <= ordinal {
            self.stream.advance()?.context("missing GIF image")?;
            #[cfg(test)]
            {
                self.decoded += 1;
            }
        }
        Ok(Cow::Borrowed(self.stream.canvas()))
    }

    #[cfg(test)]
    fn frames_decoded(&self) -> u64 {
        self.decoded
    }
}

#[cfg(test)]
#[path = "gif/tests.rs"]
mod tests;
