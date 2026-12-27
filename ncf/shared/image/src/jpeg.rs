//! A JPEG still is one opaque, EXIF-oriented image. The decoder handles
//! baseline and progressive scans and converts untagged CMYK and YCCK to RGB.
use crate::{Raster, check_size, color, zeroed_bytes};
use anyhow::{Context, Result, ensure};
use std::io::{BufRead, Seek};
use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
use zune_jpeg::JpegDecoder;

pub(crate) fn size(file: impl BufRead + Seek) -> Result<[u32; 2]> {
    let mut decoder = JpegDecoder::new(file);
    decoder.decode_headers().context("read JPEG header")?;
    let (width, height) = decoder.dimensions().context("missing JPEG dimensions")?;
    let exif = decoder.exif().map(Vec::as_slice);
    Ok(color::upright([width as u32, height as u32], exif))
}

/// Bound APP2 data before the decoder copies and joins profile fragments.
/// Ignore end markers inside metadata (for example, an EXIF thumbnail).
/// A baseline scan can otherwise succeed even without its own end marker.
fn header(bytes: &[u8]) -> Result<usize> {
    let mut rest = bytes
        .strip_prefix(&[0xff, 0xd8])
        .context("invalid JPEG header")?;
    let mut icc_len = 0;
    loop {
        ensure!(rest.first() == Some(&0xff), "truncated JPEG header");
        while rest.first() == Some(&0xff) {
            rest = &rest[1..];
        }
        let (&marker, data) = rest.split_first().context("truncated JPEG marker")?;
        let len = u16::from_be_bytes(
            data.first_chunk()
                .copied()
                .context("truncated JPEG segment")?,
        ) as usize;
        let segment = data.get(2..len).context("truncated JPEG segment")?;
        rest = &data[len..];
        if marker == 0xda {
            ensure!(
                rest.windows(2).rev().any(|p| p == [0xff, 0xd9]),
                "truncated JPEG"
            );
            return Ok(icc_len);
        }
        if marker == 0xe2 && segment.starts_with(b"ICC_PROFILE\0") {
            ensure!(segment.len() > 14, "invalid JPEG ICC segment");
            icc_len += segment.len() - 14;
            ensure!(
                icc_len <= color::MAX_ICC_BYTES,
                "JPEG ICC profile exceeds 4 MiB"
            );
        }
    }
}

pub fn decode(bytes: &[u8]) -> Result<Raster> {
    let icc_len = header(bytes)?;
    let options = DecoderOptions::default()
        .set_strict_mode(true)
        .jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    decoder.decode_headers().context("read JPEG header")?;
    let (width, height) = decoder.dimensions().context("missing JPEG dimensions")?;
    let size = [width as u32, height as u32];
    check_size(size)?;
    let icc = decoder.icc_profile();
    ensure!(
        icc.as_deref().unwrap_or_default().len() == icc_len,
        "invalid JPEG ICC segments"
    );
    let gray = decoder.input_colorspace() == Some(ColorSpace::Luma);
    let profile = icc
        .as_deref()
        .map(|bytes| color::icc(bytes, gray))
        .transpose()?;
    let mut rgba = zeroed_bytes(width * height * 4)?;
    decoder
        .decode_into(&mut rgba)
        .context("decode JPEG pixels")?;
    color::expand(&mut rgba, 3);
    color::finish(
        Raster { size, rgba },
        profile,
        decoder.exif().map(Vec::as_slice),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ExtendedColorType, ImageEncoder, codecs::jpeg::JpegEncoder};
    use moxcms::{ColorProfile, curve_from_gamma};

    // Original six-swatch control, CC0. Each 8x8 block has constant DC.
    fn swatches(orientation: u8, icc: Option<Vec<u8>>) -> Vec<u8> {
        let mut bytes = vec![];
        let mut encoder = JpegEncoder::new_with_quality(&mut bytes, 100);
        let mut exif = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
        exif.extend([orientation, 0, 0, 0, 0, 0, 0, 0]);
        encoder.set_exif_metadata(exif).unwrap();
        if let Some(profile) = icc {
            encoder.set_icc_profile(profile).unwrap();
        }
        let mut rgb = vec![];
        for y in 0..16 {
            for x in 0..24 {
                rgb.extend([32 * (1 + x / 8 + 3 * (y / 8)); 3]);
            }
        }
        encoder
            .encode(&rgb, 24, 16, ExtendedColorType::Rgb8)
            .unwrap();
        bytes
    }

    #[test]
    fn exif_orients_the_pixels_and_the_dimensions_once() {
        for (index, expected) in [
            [1, 2, 3, 4, 5, 6],
            [3, 2, 1, 6, 5, 4],
            [6, 5, 4, 3, 2, 1],
            [4, 5, 6, 1, 2, 3],
            [1, 4, 2, 5, 3, 6],
            [4, 1, 5, 2, 6, 3],
            [6, 3, 5, 2, 4, 1],
            [3, 6, 2, 5, 1, 4],
        ]
        .into_iter()
        .enumerate()
        {
            let bytes = swatches(index as u8 + 1, None);
            let image = decode(&bytes).unwrap();
            assert_eq!(image.size, if index < 4 { [24, 16] } else { [16, 24] });
            // The size alone doesn't need the pixels.
            let scan = bytes.windows(2).position(|pair| pair == [0xff, 0xda]);
            let cut = &bytes[..scan.unwrap() + 20];
            assert!(decode(cut).is_err());
            assert_eq!(size(std::io::Cursor::new(cut)).unwrap(), image.size);
            let width = image.size[0] as usize;
            for (i, label) in expected.into_iter().enumerate() {
                let (x, y) = (8 * i % width, 8 * i / width * 8);
                let offset = (y * width + x) * 4;
                let value = label * 32;
                assert_eq!(&image.rgba[offset..offset + 4], [value, value, value, 255]);
            }
        }
    }

    #[test]
    fn linear_rgb_is_converted_once() {
        let mut profile = ColorProfile::new_srgb();
        profile.cicp = None;
        profile.red_trc = Some(curve_from_gamma(1.0));
        profile.green_trc = profile.red_trc.clone();
        profile.blue_trc = profile.red_trc.clone();
        let image = decode(&swatches(1, Some(profile.encode().unwrap()))).unwrap();
        // sRGB OETF of the first linear RGB sample, 32/255.
        assert!(image.rgba[..3].iter().all(|c| c.abs_diff(99) <= 1));
        assert_eq!(image.rgba[3], 255);
    }

    #[test]
    fn grayscale_and_truncation() {
        let mut bytes = vec![];
        JpegEncoder::new_with_quality(&mut bytes, 100)
            .encode(&[76; 8 * 8], 8, 8, ExtendedColorType::L8)
            .unwrap();
        assert_eq!(decode(&bytes).unwrap().rgba, [76, 76, 76, 255].repeat(64));
        assert!(decode(&bytes[..bytes.len() - 2]).is_err());
        // EOI bytes within an APP1 segment cannot terminate the main image.
        bytes.splice(2..2, [0xff, 0xe1, 0, 4, 0xff, 0xd9]);
        assert!(decode(&bytes[..bytes.len() - 2]).is_err());
    }

    #[test]
    fn reject_incomplete_icc_profiles() {
        let mut bytes = swatches(1, Some(ColorProfile::new_srgb().encode().unwrap()));
        let tag = bytes
            .windows(12)
            .position(|chunk| chunk == b"ICC_PROFILE\0")
            .unwrap();
        bytes[tag + 13] = 2;
        assert!(decode(&bytes).is_err_and(|e| e.to_string().contains("JPEG ICC")));
    }

    #[test]
    fn untagged_cmyk_has_opaque_alpha() {
        // Original CC0 single-MCU JPEG control. The only Huffman codes are
        // zero DC and end-of-block. Each channel is therefore constant 128.
        let mut jpeg = vec![0xff, 0xd8, 0xff, 0xdb, 0, 67, 0];
        jpeg.extend([1; 64]);
        jpeg.extend([0xff, 0xc0, 0, 20, 8, 0, 8, 0, 8, 4]);
        for id in 1..=4 {
            jpeg.extend([id, 0x11, 0]);
        }
        jpeg.extend([0xff, 0xc4, 0, 38]);
        for table in [0, 0x10] {
            jpeg.extend([table, 1]);
            jpeg.extend([0; 16]);
        }
        jpeg.extend([
            0xff, 0xda, 0, 14, 4, 1, 0, 2, 0, 3, 0, 4, 0, 0, 63, 0, 0, 0xff, 0xd9,
        ]);
        assert_eq!(decode(&jpeg).unwrap().rgba, [64, 64, 64, 255].repeat(64));
    }
}
