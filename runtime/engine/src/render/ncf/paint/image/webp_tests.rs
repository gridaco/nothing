use super::*;
use std::fs;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../fixtures/images/webp")
        .join(format!("{name}.generated.webp"))
}

#[test]
fn mesh_pixels_match_stills_with_alpha_and_icc_conversion() -> Result<()> {
    // These same stills have independent libwebp and LittleCMS references
    // in render::image::tests::pixels_match_original_art_libwebp_and_littlecms.
    for name in ["decal", "opaque-lossy", "alpha-lossy", "linear-rgb"] {
        let path = fixture(name);
        let mesh = StillImage::open_mesh(&path)?;
        assert_eq!(mesh.texture()?.size, [24, 16]);
        assert!(mesh == StillImage::open(&path)?, "{name}");
        let texture = mesh.texture()?;
        let pixels = texture.accepted.as_bytes();
        assert_eq!(pixels, crate::render::image::paint_image(&path)?.rgba);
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
    assert!(format!("{err:#}").contains("ICC"));
    fs::write(&path, &valid[..valid.len() - 2])?;
    assert!(StillImage::open_mesh(&path).is_err());
    fs::copy(fixture("decal").with_extension("png"), &path)?;
    assert!(StillImage::open_mesh(&path).is_err());
    let wrong = path.with_extension("png");
    fs::write(&wrong, &valid)?;
    assert!(StillImage::open_mesh(&wrong).is_err());
    fs::write(&path, valid)?;
    let restored = StillImage::open_mesh(&path)?;
    assert_eq!(
        original.texture()?.image.unique_id(),
        restored.texture()?.image.unique_id()
    );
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
    assert_eq!(
        picture.texture()?.accepted.as_bytes(),
        crate::render::image::paint_image(&source)?.rgba
    );
    Ok(())
}
