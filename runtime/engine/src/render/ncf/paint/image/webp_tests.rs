use super::*;
use std::{
    fs,
    io::{BufReader, Write},
};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../fixtures/images/webp")
        .join(format!("{name}.generated.webp"))
}

/// The same picture without our reader, made with libwebp and LittleCMS. Its
/// colors are multiplied by alpha here.
fn reference(name: &str) -> Result<Vec<u8>> {
    let file = File::open(fixture(name).with_extension("png"))?;
    let mut reader = png::Decoder::new(BufReader::new(file)).read_info()?;
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels)?;
    assert_eq!((info.width, info.height), (24, 16));
    assert_eq!(info.color_type, png::ColorType::Rgba);
    assert_eq!(info.bit_depth, png::BitDepth::Eight);
    for pixel in pixels.chunks_exact_mut(4) {
        let alpha = u16::from(pixel[3]);
        for channel in &mut pixel[..3] {
            *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
        }
    }
    Ok(pixels)
}

#[test]
fn pixels_match_original_art_libwebp_and_littlecms() -> Result<()> {
    for (name, tolerance) in [
        ("decal", 0),
        ("opaque-lossy", 1),
        ("alpha-lossy", 1),
        ("linear-rgb", 1),
    ] {
        let texture = StillImage::open(&fixture(name))?.texture()?;
        assert_eq!(texture.size(), [24, 16]);
        let expected = reference(name)?;
        assert_eq!(texture.bytes().len(), expected.len());
        for (index, (&got, want)) in texture.bytes().iter().zip(expected).enumerate() {
            let allowed = if index % 4 == 3 { 0 } else { tolerance };
            assert!(
                got.abs_diff(want) <= allowed,
                "{name} byte {index}: decoded {got}, expected {want} ±{allowed}"
            );
        }
    }
    Ok(())
}

#[test]
fn lossless_webp_uses_pixel_alpha_even_when_the_header_hint_is_clear() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("art.webp");
    for name in ["decal", "linear-rgb"] {
        let mut bytes = fs::read(fixture(name))?;
        fs::write(&path, &bytes)?;
        let expected = StillImage::open(&path)?.texture()?;
        let alphas = expected.bytes().chunks_exact(4).map(|pixel| pixel[3]);
        assert!(alphas.into_iter().any(|alpha| (1..255).contains(&alpha)));
        let lossless = bytes.windows(4).position(|v| v == b"VP8L").unwrap();
        // alpha_is_used is bit 28 of the lossless dimensions word after 0x2f.
        bytes[lossless + 12] &= !0x10;
        if &bytes[12..16] == b"VP8X" {
            bytes[20] &= !0x10;
        }
        fs::write(&path, &bytes)?;
        let shown = StillImage::open(&path)?.texture()?;
        assert_eq!(shown.bytes(), expected.bytes(), "{name}");
    }
    Ok(())
}

#[test]
fn validate_canvas_and_payload_before_accepting_a_webp() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("candidate.webp");
    let refusal = |bytes: &[u8]| -> Result<String> {
        fs::write(&path, bytes)?;
        let error = StillImage::open(&path).err().context("it was accepted")?;
        Ok(format!("{error:#}"))
    };
    let mut bytes = fs::read(fixture("decal"))?;
    assert_eq!(&bytes[12..16], b"VP8L");
    let shape = u32::from_le_bytes(bytes[21..25].try_into()?);
    bytes[21..25].copy_from_slice(&((shape & !0x3fff) | 8192).to_le_bytes());
    let error = refusal(&bytes)?;
    assert!(error.contains("8193"), "{error}");

    // Valid 24×16 VP8L header and RIFF extents, with all compressed sample data removed.
    bytes[21..25].copy_from_slice(&shape.to_le_bytes());
    bytes.truncate(25);
    bytes.push(0);
    bytes[4..8].copy_from_slice(&18u32.to_le_bytes());
    bytes[16..20].copy_from_slice(&5u32.to_le_bytes());
    let error = refusal(&bytes)?;
    assert!(error.contains("candidate.webp"), "{error}");
    Ok(())
}

#[test]
fn an_oversized_file_and_an_oversized_profile_are_refused() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("oversize.webp");
    let mut header = fs::read(fixture("linear-rgb"))?;
    // Retain RIFF, VP8X, and the ICCP chunk header. The sparse payload tests
    // input accounting independently of the limits on decoded dimensions.
    let profile = header.windows(4).position(|b| b == b"ICCP").unwrap();
    header.truncate(profile + 8);
    for (payload, diagnostic) in [
        (4 * 1024 * 1024 + 2u32, "icc"),
        (256 * 1024 * 1024u32, "encoded"),
    ] {
        let file_len = header.len() as u32 + payload;
        header[4..8].copy_from_slice(&(file_len - 8).to_le_bytes());
        header[profile + 4..].copy_from_slice(&payload.to_le_bytes());
        let mut file = File::create(&path)?;
        file.write_all(&header)?;
        file.set_len(u64::from(file_len))?;
        drop(file);
        let error = StillImage::open(&path).err().expect("input exceeds budget");
        assert!(format!("{error:#}").to_lowercase().contains(diagnostic));
    }
    Ok(())
}

#[test]
fn mesh_pixels_match_stills_with_alpha_and_icc_conversion() -> Result<()> {
    for name in ["decal", "opaque-lossy", "alpha-lossy", "linear-rgb"] {
        let path = fixture(name);
        let mesh = StillImage::open_mesh(&path)?;
        assert_eq!(mesh.texture()?.size(), [24, 16]);
        assert!(mesh == StillImage::open(&path)?, "{name}");
        let texture = mesh.texture()?;
        let pixels = texture.bytes();
        assert!(
            pixels
                .chunks_exact(4)
                .all(|p| p[..3].iter().all(|c| *c <= p[3]))
        );
        if name != "opaque-lossy" {
            assert!(pixels.chunks_exact(4).any(|p| (1..=254).contains(&p[3])));
        }
    }
    Ok(())
}

#[test]
fn one_frame_and_multiframe_animations_are_never_mesh_stills() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("texture.WeBp");
    let mut bytes = fs::read(fixture("animated"))?;
    let second_frame = bytes
        .windows(4)
        .enumerate()
        .filter(|(_, tag)| *tag == b"ANMF")
        .nth(1)
        .context("second frame")?
        .0;
    let check = |data: &[u8]| -> Result<()> {
        fs::write(&file, data)?;
        let err = StillImage::open_mesh(&file)
            .err()
            .expect("animation accepted");
        let diagnostic = format!("{err:#}");
        assert!(
            diagnostic.contains("animated WebP") && diagnostic.contains("texture.WeBp"),
            "{diagnostic}"
        );
        Ok(())
    };
    check(&bytes)?;
    bytes.truncate(second_frame);
    bytes[4..8].copy_from_slice(&(second_frame as u32 - 8).to_le_bytes());
    check(&bytes)?;
    // Hiding the animation flag must not hide ANIM or ANMF chunks.
    bytes[20] &= !2;
    check(&bytes)?;
    Ok(())
}

#[test]
fn cached_webp_stays_immutable_on_invalid_replacements_and_undo() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("texture.WEBP");
    let valid = fs::read(fixture("linear-rgb"))?;
    fs::write(&path, &valid)?;
    let original = StillImage::open_mesh(&path)?;
    let mut bad = valid.clone();
    let icc = bad.windows(4).position(|word| word == b"acsp").unwrap();
    bad[icc..icc + 4].fill(0);
    fs::write(&path, bad)?;
    let err = StillImage::open_mesh(&path).err().expect("invalid profile");
    let message = format!("{err:#}");
    assert!(
        message.contains("ICC") && message.contains("texture.WEBP"),
        "{message}"
    );
    fs::write(&path, &valid[..valid.len() - 2])?;
    assert!(StillImage::open_mesh(&path).is_err());
    fs::copy(fixture("decal").with_extension("png"), &path)?;
    assert!(StillImage::open_mesh(&path).is_err());
    let wrong = path.with_extension("png");
    fs::write(&wrong, &valid)?;
    assert!(StillImage::open_mesh(&wrong).is_err());
    fs::write(&path, valid)?;
    let restored = StillImage::open_mesh(&path)?;
    assert!(Arc::ptr_eq(
        original.texture()?.bytes(),
        restored.texture()?.bytes()
    ));
    Ok(())
}

#[cfg(unix)]
#[test]
fn mesh_checks_authored_suffix_even_for_a_cached_symlink_target() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("asset");
    fs::copy(fixture("decal"), &source)?;
    let webp = source.with_extension("webp");
    let png = source.with_extension("png");
    std::os::unix::fs::symlink(&source, &webp)?;
    std::os::unix::fs::symlink(&source, &png)?;
    let picture = StillImage::open_mesh(&webp)?;
    assert!(StillImage::open_mesh(&png).is_err());
    assert_eq!(**picture.texture()?.bytes(), reference("decal")?);
    Ok(())
}
