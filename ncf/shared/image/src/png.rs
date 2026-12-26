//! PNG stills. Reject animation even when its default image is a standalone
//! fallback. Normalize palette, transparency and depth in the PNG decoder.
//! Brushes only read the alpha, and that of an animation's default image, too.
use crate::{Raster, check_size, color, zeroed_bytes};
use anyhow::{Context, Result, ensure};
use moxcms::{Chromaticity, CicpProfile, ColorPrimaries, ColorProfile, curve_from_gamma};
use png::{
    BitDepth, ColorType, DecodeOptions, Decoder, Info, Reader, ScaledFloat, Transformations,
};
use std::io::{Cursor, Read, Seek, SeekFrom};

/// Walks over all chunks, because the orientation can stand behind the pixels.
/// Nothing is checked on the way, and a damaged image may end anywhere.
pub(crate) fn size(mut file: impl Read + Seek) -> Result<[u32; 2]> {
    file.seek_relative(8)?; // The signature.
    let (mut size, mut has_pixels, mut exif) = (None, false, None);
    let mut head = [0; 8];
    while file.read_exact(&mut head).is_ok() {
        let (length, kind) = halves(head);
        let length = u32::from_be_bytes(length);
        let mut rest = i64::from(length) + 4; // The checksum comes last.
        match &kind {
            b"IHDR" if size.is_none() => {
                file.read_exact(&mut head)?;
                rest -= 8;
                let (width, height) = halves(head);
                size = Some([width, height].map(u32::from_be_bytes));
            }
            b"eXIf" if exif.is_none() => {
                let mut data = Vec::new();
                rest -= file.by_ref().take(length.into()).read_to_end(&mut data)? as i64;
                exif = Some(data);
            }
            b"IDAT" if !has_pixels => {
                has_pixels = true;
                skip_alike(&mut file, head)?;
            }
            b"IEND" => break,
            _ => {}
        }
        file.seek_relative(rest)?;
    }
    ensure!(has_pixels, "PNG has no pixels");
    let size = size.context("PNG has no size")?;
    Ok(color::upright(size, exif.as_deref()))
}

/// Programs cut the pixels into pieces of one length, often into a thousand.
/// This goes from the first of them to the last that is as long. It looks as
/// far away as possible first, where most files have it, and then halves the
/// way. So little of a file is read, and a whole folder can be asked.
/// The file stands behind the head of a piece before and after.
fn skip_alike(file: &mut (impl Read + Seek), head: [u8; 8]) -> Result<()> {
    let (length, _) = halves(head);
    let piece = u64::from(u32::from_be_bytes(length)) + 12;
    let mut last = file.stream_position()?;
    let end = file.seek(SeekFrom::End(0))?;
    // So many more fit in whole.
    let mut room = (end.saturating_sub(last) / piece).saturating_sub(1);
    let mut step = room;
    while step > 0 {
        let next = last + step * piece;
        let mut found = [0; 8];
        file.seek(SeekFrom::Start(next - 8))?;
        file.read_exact(&mut found)?;
        if found == head {
            last = next;
            room -= step;
        } else {
            room = step - 1;
        }
        step = room.div_ceil(2);
    }
    file.seek(SeekFrom::Start(last))?;
    Ok(())
}

fn halves([a, b, c, d, rest @ ..]: [u8; 8]) -> ([u8; 4], [u8; 4]) {
    ([a, b, c, d], rest)
}

/// The alpha of a PNG, as the file states it for each pixel of its static
/// image. This is how a brush reads artwork: nothing turns the image, no color
/// is converted, and what an animation shows later isn't read.
pub struct Alpha<'a>(Reader<Cursor<&'a [u8]>>);

impl<'a> Alpha<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<Self> {
        let mut options = DecodeOptions::default();
        options.set_ignore_adler32(false);
        let mut decoder = Decoder::new_with_options(Cursor::new(bytes), options);
        decoder.set_transformations(Transformations::EXPAND);
        Ok(Self(decoder.read_info()?))
    }

    /// The pixel grid. Ask for it first, to refuse what is too large.
    pub fn size(&self) -> [u32; 2] {
        let info = self.0.info();
        [info.width, info.height]
    }

    /// From 0 to 255, row by row. An image without alpha is opaque.
    pub fn read(mut self) -> Result<Vec<u8>> {
        let size = self.size();
        let length = self.0.output_buffer_size().context("PNG is too large")?;
        let mut samples = zeroed_bytes(length)?;
        let frame = self.0.next_frame(&mut samples)?;
        ensure!(
            [frame.width, frame.height] == size,
            "PNG has no static image of its full size"
        );
        let channels = frame.color_type.samples();
        Ok(match (frame.color_type, frame.bit_depth) {
            (ColorType::GrayscaleAlpha | ColorType::Rgba, BitDepth::Sixteen) => samples
                .chunks_exact(2 * channels)
                .map(|pixel| {
                    let alpha =
                        u16::from_be_bytes([pixel[pixel.len() - 2], pixel[pixel.len() - 1]]);
                    ((u32::from(alpha) + 128) / 257) as u8
                })
                .collect(),
            (ColorType::GrayscaleAlpha | ColorType::Rgba, _) => samples
                .chunks_exact(channels)
                .map(|pixel| pixel[channels - 1])
                .collect(),
            _ => vec![255; size[0] as usize * size[1] as usize],
        })
    }
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Raster> {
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
    use std::io::BufReader;

    /// Metadata that says to turn the image by a quarter.
    const TURNED: &[u8] = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";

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
    fn alpha_is_what_the_file_states() {
        let alpha = |bytes: &[u8]| {
            let image = Alpha::open(bytes).unwrap();
            assert_eq!(image.size(), [2, 1]);
            image.read().unwrap()
        };
        let rgba = [1, 2, 3, 0, 4, 5, 6, 127];
        // Neither a color space nor an animation changes it.
        for bytes in [
            make(ColorType::Rgba, &rgba, |_| {}),
            make(ColorType::Rgba, &rgba, |e| {
                e.set_source_gamma(ScaledFloat::new(1.0))
            }),
            make(ColorType::Rgba, &rgba, |e| e.set_animated(1, 0).unwrap()),
        ] {
            assert_eq!(alpha(&bytes), [0, 127]);
        }
        // The nearest of 256 steps. 0x0181 is 1.498 of them, and 0x0182 is 1.502.
        let deep = [0, 0, 1, 0x81, 0, 0, 1, 0x82];
        let bytes = make(ColorType::GrayscaleAlpha, &deep, |e| {
            e.set_depth(BitDepth::Sixteen)
        });
        assert_eq!(alpha(&bytes), [1, 2]);
        let palette = make(ColorType::Indexed, &[0b0100_0000], |e| {
            e.set_depth(BitDepth::One);
            e.set_palette([7, 8, 9, 10, 11, 12].to_vec());
            e.set_trns([128].to_vec());
        });
        assert_eq!(alpha(&palette), [128, 255]);
        let key = make(ColorType::Grayscale, &[9, 8], |e| {
            e.set_trns([0, 9].to_vec())
        });
        assert_eq!(alpha(&key), [0, 255]);
        let opaque = make(ColorType::Rgb, &[1, 2, 3, 4, 5, 6], |_| {});
        assert_eq!(alpha(&opaque), [255, 255]);
    }

    #[test]
    fn a_damaged_image_still_has_a_size() {
        let bytes = make(ColorType::Rgba, &[7; 8], |_| {});
        // Without its last chunk, and in the middle of its pixels.
        for cut in [&bytes[..bytes.len() - 12], &bytes[..bytes.len() - 20]] {
            assert_eq!(size(Cursor::new(cut)).unwrap(), [2, 1]);
            assert!(decode(cut).is_err());
            assert!(Alpha::open(cut).unwrap().read().is_err());
        }
        // Nothing but a header isn't an image.
        assert!(size(Cursor::new(&bytes[..33])).is_err());
        // Apps for iPhone hold images that begin with a chunk of Apple's.
        let apple = [
            &bytes[..8],
            b"\0\0\0\x04CgBI\x50\0\x20\x06\x2c\xb8\x77\x66",
            &bytes[8..],
        ];
        let apple = apple.concat();
        assert_eq!(size(Cursor::new(&apple)).unwrap(), [2, 1]);
        assert!(decode(&apple).is_err());
        assert!(Alpha::open(&apple).is_err());
    }

    /// Counts what is read of a file.
    struct Counted<'a>(Cursor<&'a [u8]>, &'a mut usize);

    impl Read for Counted<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            let read = self.0.read(buffer)?;
            *self.1 += read;
            Ok(read)
        }
    }

    impl Seek for Counted<'_> {
        fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
            self.0.seek(to)
        }
    }

    #[test]
    fn a_size_is_found_without_reading_all_pixels() {
        let chunk = |kind: &[u8; 4], data: &[u8]| {
            let length = (data.len() as u32).to_be_bytes();
            [&length[..], kind, data, &[0; 4]].concat()
        };
        let header = b"\0\0\0\x02\0\0\0\x01\x08\x06\0\0\0";
        // ffmpeg makes pieces of this length and a shorter one at the end. If
        // much stands behind them, the last of them has to be looked for.
        let piece = chunk(b"IDAT", &[7; 4096]);
        for count in (0..70).chain([995]) {
            for (rest, note, most) in [(300, 20, 32 << 10), (4000, 9000, 128 << 10)] {
                let image = [
                    b"\x89PNG\r\n\x1a\n".to_vec(),
                    chunk(b"IHDR", header),
                    piece.repeat(count),
                    chunk(b"IDAT", &vec![7; rest]),
                    chunk(b"tEXt", &vec![b'a'; note]),
                    chunk(b"eXIf", TURNED),
                    chunk(b"IEND", &[]),
                ]
                .concat();
                let mut read = 0;
                let file = BufReader::new(Counted(Cursor::new(&image), &mut read));
                assert_eq!(size(file).unwrap(), [1, 2], "{count} pieces");
                assert!(read <= most, "{read} bytes read of {}", image.len());
                // Without its end nothing says that it turns.
                let cut = &image[..image.len() - note - 100];
                assert_eq!(size(Cursor::new(cut)).unwrap(), [2, 1]);
            }
        }
    }

    #[test]
    fn an_orientation_turns_the_image_but_not_its_alpha() {
        for behind in [false, true] {
            let mut bytes = Vec::new();
            let mut encoder = Encoder::new(&mut bytes, 2, 1);
            encoder.set_color(ColorType::Rgba);
            let mut writer = encoder.write_header().unwrap();
            if !behind {
                writer.write_chunk(png::chunk::eXIf, TURNED).unwrap();
            }
            writer
                .write_image_data(&[1, 1, 1, 50, 2, 2, 2, 60])
                .unwrap();
            if behind {
                writer.write_chunk(png::chunk::eXIf, TURNED).unwrap();
            }
            drop(writer);
            assert_eq!(decode(&bytes).unwrap().size, [1, 2]);
            assert_eq!(size(Cursor::new(&bytes)).unwrap(), [1, 2]);
            let alpha = Alpha::open(&bytes).unwrap();
            assert_eq!(alpha.size(), [2, 1]);
            assert_eq!(alpha.read().unwrap(), [50, 60]);
        }
    }

    #[test]
    fn reject_animation_even_with_one_frame() {
        let bytes = make(ColorType::Rgba, &[0; 8], |e| e.set_animated(1, 0).unwrap());
        assert!(decode(&bytes).is_err_and(|e| e.to_string().contains("APNG")));
    }
}
