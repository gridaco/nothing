//! PNG stills. Reject animation even when its default image is a standalone
//! fallback. Normalize palette, transparency and depth in the PNG decoder.
use crate::{Raster, check_size, color, zeroed_bytes};
use anyhow::{Result, ensure};
use moxcms::{Chromaticity, CicpProfile, ColorPrimaries, ColorProfile, curve_from_gamma};
use png::{ColorType, DecodeOptions, Decoder, Info, ScaledFloat, Transformations};
use std::io::Cursor;

pub fn decode(bytes: &[u8]) -> Result<Raster> {
    let mut options = DecodeOptions::default();
    options.set_ignore_adler32(false);
    options.set_skip_ancillary_crc_failures(false);
    options.set_ignore_text_chunk(true);
    let mut decoder = Decoder::new_with_options(Cursor::new(bytes), options);
    decoder.set_transformations(Transformations::normalize_to_color8());
    let header = decoder.read_header_info()?;
    let size = [header.width, header.height];
    check_size(size)?;
    let mut reader = decoder.read_info()?;
    ensure!(
        reader.info().animation_control.is_none(),
        "animated PNG (APNG) is not a still image"
    );
    let profile = profile(reader.info())?;
    let mut rgba = zeroed_bytes(size[0] as usize * size[1] as usize * 4)?;
    let frame = reader.next_frame(&mut rgba)?;
    reader.finish()?;
    color::expand(&mut rgba, frame.color_type.samples());
    color::finish(
        Raster { size, rgba },
        profile,
        reader.info().exif_metadata.as_deref(),
    )
}

fn chromaticity((x, y): (ScaledFloat, ScaledFloat)) -> Chromaticity {
    Chromaticity::new(x.into_value(), y.into_value())
}

/// Prefer a recognized full-range cICP definition, then iCCP or sRGB.
/// gAMA and cHRM describe the transfer and primaries independently.
fn profile(info: &Info<'_>) -> Result<Option<ColorProfile>> {
    if let Some(c) = info.coding_independent_code_points
        && c.is_video_full_range_image
        && let (Ok(color_primaries), Ok(transfer_characteristics), Ok(matrix_coefficients)) = (
            c.color_primaries.try_into(),
            c.transfer_function.try_into(),
            c.matrix_coefficients.try_into(),
        )
    {
        let profile = ColorProfile::new_from_cicp(CicpProfile {
            color_primaries,
            transfer_characteristics,
            matrix_coefficients,
            full_range: true,
        });
        if profile.red_trc.is_some() {
            return Ok(Some(profile));
        }
    }
    if let Some(icc) = info.icc_profile.as_deref() {
        let gray = matches!(
            info.color_type,
            ColorType::Grayscale | ColorType::GrayscaleAlpha
        );
        return color::icc(icc, gray).map(Some);
    }
    if info.srgb.is_some() || (info.gama_chunk.is_none() && info.chrm_chunk.is_none()) {
        return Ok(None);
    }
    let mut profile = ColorProfile::new_srgb();
    if let Some(c) = info.chrm_chunk {
        profile.update_rgb_colorimetry(
            chromaticity(c.white).to_xyyb(),
            ColorPrimaries {
                red: chromaticity(c.red),
                green: chromaticity(c.green),
                blue: chromaticity(c.blue),
            },
        );
    }
    if let Some(gamma) = info.gama_chunk {
        ensure!(gamma.into_value() > 0.0, "invalid PNG gamma");
        profile.cicp = None;
        let curve = curve_from_gamma(gamma.into_value().recip());
        profile.red_trc = Some(curve.clone());
        profile.green_trc = Some(curve.clone());
        profile.blue_trc = Some(curve);
    }
    Ok(Some(profile))
}

#[cfg(test)]
mod tests {
    use super::*;
    use png::{BitDepth, Encoder};

    fn make(
        color: ColorType,
        pixels: &[u8],
        setup: impl FnOnce(&mut Encoder<'_, &mut Vec<u8>>),
    ) -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut encoder = Encoder::new(&mut bytes, 2, 1);
            encoder.set_color(color);
            setup(&mut encoder);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(pixels)
                .unwrap();
        }
        bytes
    }

    #[test]
    fn straight_alpha_and_opaque_rgb() {
        let pixels = [1, 2, 3, 0, 4, 5, 6, 127];
        let bytes = make(ColorType::Rgba, &pixels, |_| {});
        assert_eq!(decode(&bytes).unwrap().rgba, pixels);
        assert!(decode(&bytes[..bytes.len() - 1]).is_err());
        let rgb = make(ColorType::Rgb, &[1, 2, 3, 4, 5, 6], |_| {});
        assert_eq!(decode(&rgb).unwrap().rgba, [1, 2, 3, 255, 4, 5, 6, 255]);
    }

    #[test]
    fn packed_palette_and_grayscale_alpha() {
        let bytes = make(ColorType::Indexed, &[0b0100_0000], |e| {
            e.set_depth(BitDepth::One);
            e.set_palette([7, 8, 9, 10, 11, 12].to_vec());
            e.set_trns([128, 0].to_vec());
        });
        assert_eq!(decode(&bytes).unwrap().rgba, [7, 8, 9, 128, 10, 11, 12, 0]);
        let gray = make(ColorType::GrayscaleAlpha, &[11, 12, 13, 14], |_| {});
        assert_eq!(
            decode(&gray).unwrap().rgba,
            [11, 11, 11, 12, 13, 13, 13, 14]
        );
    }

    #[test]
    fn linear_gamma_preserves_alpha() {
        let pixels = [128, 128, 128, 10, 255, 0, 255, 0];
        let bytes = make(ColorType::Rgba, &pixels, |e| {
            e.set_source_gamma(ScaledFloat::new(1.0))
        });
        let image = decode(&bytes).unwrap();
        assert!(image.rgba[..3].iter().all(|c| c.abs_diff(188) <= 1));
        assert_eq!(&image.rgba[3..], &pixels[3..]);
    }

    #[test]
    fn gray_icc_precedes_gamma_and_keeps_alpha() {
        let mut bytes = vec![];
        let mut info = Info::with_size(1, 1);
        info.color_type = ColorType::GrayscaleAlpha;
        info.bit_depth = BitDepth::Eight;
        info.source_gamma = Some(ScaledFloat::new(0.45455));
        info.icc_profile = Some(
            ColorProfile::new_gray_with_gamma(1.0)
                .encode()
                .unwrap()
                .into(),
        );
        Encoder::with_info(&mut bytes, info)
            .unwrap()
            .write_header()
            .unwrap()
            .write_image_data(&[128, 17])
            .unwrap();
        let image = decode(&bytes).unwrap();
        assert!(
            image.rgba[..3].iter().all(|c| c.abs_diff(188) <= 1),
            "{:?}",
            image.rgba
        );
        assert_eq!(image.rgba[3], 17);
    }

    #[test]
    fn reject_animation_even_with_one_frame() {
        let bytes = make(ColorType::Rgba, &[0; 8], |e| e.set_animated(1, 0).unwrap());
        assert!(decode(&bytes).is_err_and(|e| e.to_string().contains("APNG")));
    }
}
