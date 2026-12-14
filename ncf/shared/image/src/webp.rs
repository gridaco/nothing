//! Shared WebP still decoder. Streaming media probes and immutable mesh
//! snapshots use the same container checks, alpha handling and ICC transform.
//! Return straight, encoded-sRGB RGBA8 so each painter can premultiply at
//! its own precision before filtering.
use anyhow::{Context, Result, ensure};
use image_webp::WebPDecoder;
use moxcms::{
    ColorProfile, DataColorSpace, Layout, RenderingIntent, Transform8BitExecutor, TransformOptions,
};
use std::{
    io::{self, BufReader, Cursor, Read, Seek, SeekFrom},
    sync::Arc,
};

pub use crate::color::{MAX_ICC_BYTES, apply_profile};
use crate::{MAX_FILE_BYTES, zeroed_bytes};

pub struct Still<R>(WebPDecoder<BufReader<DecoderInput<R>>>);

/// image-webp 0.2 selects RGB output from the header and drops the decoded alpha.
/// For a lossless payload, request RGBA in its view of the header. The compressed
/// pixels and the source file stay intact. Keep reads and size probes streaming.
struct DecoderInput<R> {
    source: R,
    position: u64,
    alpha_flag: Option<u64>,
}

impl<R: Read> Read for DecoderInput<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.source.read(buffer)?;
        if let Some(at) = self.alpha_flag
            && (self.position..self.position + count as u64).contains(&at)
        {
            buffer[(at - self.position) as usize] |= 0x10;
        }
        self.position += count as u64;
        Ok(count)
    }
}

impl<R: Seek> Seek for DecoderInput<R> {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        self.position = self.source.seek(position)?;
        Ok(self.position)
    }
}

/// The codec reads VP8 plane dimensions before comparing them to the VP8X
/// canvas. Check chunk extents and those plane dimensions before pixel allocation.
fn check_container<R: Read + Seek>(
    reader: &mut BufReader<R>,
    end: u64,
    limits: &Limits,
    animated_error: &'static str,
) -> Result<Option<u64>> {
    ensure!(end <= MAX_FILE_BYTES, "WebP exceeds 256 MiB encoded limit");
    let mut header = [0; 12];
    reader.read_exact(&mut header)?;
    ensure!(
        &header[..4] == b"RIFF" && &header[8..] == b"WEBP",
        "invalid WebP RIFF header"
    );
    ensure!(
        u64::from(u32::from_le_bytes(header[4..8].try_into()?)) + 8 == end,
        "invalid WebP RIFF length"
    );
    let mut offset = 12;
    let mut expects_icc = false;
    let mut has_icc = false;
    let mut extended = false;
    let mut alpha_flag = None;
    while offset < end {
        let first = offset == 12;
        let mut header = [0; 8];
        reader.read_exact(&mut header)?;
        let len = u64::from(u32::from_le_bytes(header[4..8].try_into()?));
        offset += 8 + len + (len & 1);
        ensure!(offset <= end, "truncated WebP chunk");
        let inspected = match &header[..4] {
            b"VP8X" => {
                ensure!(first, "unexpected WebP extended header");
                extended = true;
                ensure!(len == 10, "invalid WebP extended header size");
                let mut flags = [0];
                reader.read_exact(&mut flags)?;
                ensure!(flags[0] & 2 == 0, animated_error);
                expects_icc = flags[0] & 0x20 != 0;
                1
            }
            b"VP8 " => {
                ensure!(len >= 10, "truncated VP8 header");
                let mut frame = [0; 10];
                reader.read_exact(&mut frame)?;
                let [width, height] = lossy_plane_size(&frame)?;
                limits.check(width, height)?;
                10
            }
            b"ALPH" if extended => {
                alpha_flag = Some(20);
                0
            }
            b"VP8L" => {
                ensure!(len >= 5, "truncated VP8L header");
                // image-webp selects output channels from VP8X flags on an
                // extended still or from bit 28 of the size word on simple VP8L.
                if first {
                    alpha_flag = Some(24);
                } else if extended {
                    alpha_flag = Some(20);
                }
                0
            }
            b"ICCP" => {
                ensure!(
                    len <= MAX_ICC_BYTES as u64,
                    "WebP ICC profile exceeds 4 MiB"
                );
                ensure!(!has_icc, "duplicate WebP ICC profile");
                has_icc = true;
                0
            }
            b"ANIM" | b"ANMF" => anyhow::bail!(animated_error),
            _ => 0,
        };
        // Keep small chunks in the BufReader when possible.
        reader.seek_relative((len + (len & 1) - inspected) as i64)?;
    }
    ensure!(expects_icc == has_icc, "inconsistent WebP ICC profile flag");
    reader.rewind()?;
    Ok(alpha_flag)
}

pub fn lossy_plane_size(header: &[u8]) -> Result<[u32; 2]> {
    ensure!(header.len() >= 10, "truncated VP8 header");
    let w = u16::from_le_bytes([header[6], header[7]]) & 0x3fff;
    let h = u16::from_le_bytes([header[8], header[9]]) & 0x3fff;
    Ok([u32::from(w), u32::from(h)])
}

struct Limits {
    dimension: u32,
    pixels: u64,
}

impl Limits {
    fn check(&self, width: u32, height: u32) -> Result<()> {
        ensure!(
            [width, height]
                .into_iter()
                .all(|n| (1..=self.dimension).contains(&n))
                && u64::from(width) * u64::from(height) <= self.pixels,
            "invalid WebP dimensions {width}x{height} (maximum {} per axis, {} pixels)",
            self.dimension,
            self.pixels
        );
        Ok(())
    }
}

impl<'a> Still<Cursor<&'a [u8]>> {
    pub fn from_bytes(bytes: &'a [u8], max_dimension: u32, max_pixels: u64) -> Result<Self> {
        Self::from_reader(
            Cursor::new(bytes),
            bytes.len() as u64,
            max_dimension,
            max_pixels,
            "animated WebP is not a still image",
        )
    }
}

impl<R: Read + Seek> Still<R> {
    /// The reader starts at the RIFF signature. Probe without reading compressed pixels.
    pub fn from_reader(
        source: R,
        end: u64,
        max_dimension: u32,
        max_pixels: u64,
        animated_error: &'static str,
    ) -> Result<Self> {
        let limits = Limits {
            dimension: max_dimension,
            pixels: max_pixels,
        };
        let mut reader = BufReader::new(source);
        let alpha_flag = check_container(&mut reader, end, &limits, animated_error)?;
        let mut decoder = WebPDecoder::new(BufReader::new(DecoderInput {
            source: reader.into_inner(),
            position: 0,
            alpha_flag,
        }))?;
        ensure!(!decoder.is_animated(), animated_error);
        let (width, height) = decoder.dimensions();
        limits.check(width, height)?;
        decoder.set_memory_limit(MAX_ICC_BYTES);
        Ok(Self(decoder))
    }

    pub fn size(&self) -> [u32; 2] {
        let (w, h) = self.0.dimensions();
        [w, h]
    }

    pub fn decode_straight(mut self) -> Result<Vec<u8>> {
        let size = self.size();
        let rgba_len = (size[0] as usize)
            .checked_mul(size[1] as usize)
            .and_then(|n| n.checked_mul(4))
            .context("WebP raster size overflow")?;
        let source_len = self.0.output_buffer_size().context("WebP size overflow")?;
        let icc = self.0.icc_profile().context("read WebP ICC profile")?;
        let alpha = self.0.has_alpha();
        let mut rgba = zeroed_bytes(rgba_len)?;
        self.0.set_memory_limit(rgba_len);
        self.0.read_image(&mut rgba[..source_len])?;
        if let Some(profile) = icc {
            let layout = if alpha { Layout::Rgba } else { Layout::Rgb };
            let transform = srgb_transform(&profile, layout)?;
            apply_profile(
                &*transform,
                if alpha { 4 } else { 3 },
                size[0] as usize,
                &mut rgba[..source_len],
            )?;
        }
        if !alpha {
            crate::color::expand(&mut rgba, 3);
        }
        Ok(rgba)
    }
}

pub fn srgb_transform(icc: &[u8], layout: Layout) -> Result<Arc<Transform8BitExecutor>> {
    let profile = ColorProfile::new_from_slice(icc).context("invalid WebP ICC profile")?;
    ensure!(
        profile.color_space == DataColorSpace::Rgb,
        "WebP ICC profile must describe RGB"
    );
    profile
        .create_transform_8bit(
            layout,
            &ColorProfile::new_srgb(),
            layout,
            TransformOptions {
                rendering_intent: RenderingIntent::RelativeColorimetric,
                ..Default::default()
            },
        )
        .context("unsupported WebP ICC profile")
}
