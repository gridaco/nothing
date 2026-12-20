#![cfg(all(target_os = "macos", feature = "host-audio"))]

use anyhow::{Context, Result, ensure};
use nothing_engine::{
    editor::{EditorOpening, EditorSession, OpeningCancellation, Saving},
    render_policy::RenderPolicy,
    render_runtime::RenderSize,
};
use std::{fs, path::Path, process::Command};

fn write_vfr(path: &Path) -> Result<()> {
    // Keep two frames of each four-frame block, retaining their original PTS.
    let output = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=64x36:rate=24:duration=1",
            "-vf",
            "select='not(mod(n,4))+eq(mod(n,4),1)'",
            "-fps_mode",
            "vfr",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-color_range",
            "tv",
            "-x264-params",
            "colorprim=bt709:transfer=bt709:colormatrix=bt709",
        ])
        .arg(path)
        .output()?;
    ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

fn fixture(root: &Path) -> Result<()> {
    fs::create_dir(root.join("child"))?;
    fs::write(
        root.join("composition.timeline"),
        "composition fps 24/1 size 64x36\n[0,6) V1 child in 2\n[0,1) A1 cue.wav\n",
    )?;
    fs::write(
        root.join("child/composition.timeline"),
        "composition fps 24/1 size 64x36\n[0,8) V1 card.nothing\n",
    )?;
    fs::write(
        root.join("child/card.nothing"),
        r#"<scene width="64" height="36" frame-rate="24">
            <sequence href="movie.nothing" begin="0f" dur="8f" source-start="1/24s"/>
            <sequence href="late.mp4" begin="9f" dur="1f" source-start="0s"/>
        </scene>"#,
    )?;
    fs::write(
        root.join("child/movie.nothing"),
        r#"<scene width="64" height="36" frame-rate="24">
            <sequence href="first.mp4" begin="0f" dur="9f" source-start="1/24s"/>
        </scene>"#,
    )?;
    write_vfr(&root.join("child/first.mp4"))?;
    fs::copy(root.join("child/first.mp4"), root.join("child/late.mp4"))?;
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../templates/blank/assets/cue.wav"),
        root.join("cue.wav"),
    )?;
    Ok(())
}

#[test]
fn opening_picture_matches_fitted_nested_vfr_and_keeps_full_validation() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    fixture(root)?;
    let policy = RenderPolicy::BestEffort;
    let size = RenderSize::Fit([32, 18]);
    let cancellation = OpeningCancellation::default();

    let mut full = EditorSession::open_unpresented_with_policy(root, Saving::Manual, policy)?;
    full.viewer_mut().set_picture_size(size)?;
    let expected = full.render(0, 0)?;
    assert_eq!(expected.size, [32, 18]);
    assert!(expected.rgba.chunks_exact(4).any(|p| p[..3] != [0, 0, 0]));
    let check_picture = |picture: Option<nothing_engine::Frame>| -> Result<()> {
        let picture = picture.context("opening picture was deferred to full acceptance")?;
        assert_eq!(picture.trace.request.timeline_frame, 0);
        assert_eq!(picture.rgba, expected.rgba);
        assert_eq!(picture.diagnostics, expected.diagnostics);
        Ok(())
    };
    let mut accepted = EditorOpening::prepare(root, policy, 0, size, &cancellation, check_picture)?
        .accept(Saving::Manual)?;
    assert_eq!(accepted.viewer().waveforms(), full.viewer().waveforms());
    accepted.viewer_mut().set_picture_size(size)?;
    assert_eq!(accepted.render(0, 0)?.rgba, expected.rgba);
    drop((accepted, full));

    let late = root.join("child/late.mp4");
    fs::write(&late, b"bad movie")?;
    let late_failure = EditorOpening::prepare(root, policy, 0, size, &cancellation, check_picture)
        .err()
        .context("accepted a malformed, unsampled movie")?;
    let full_failure = EditorSession::open_unpresented_with_policy(root, Saving::Manual, policy)
        .err()
        .context("legacy open accepted a malformed movie")?;
    for error in [late_failure, full_failure] {
        assert!(format!("{error:#}").contains("late.mp4"), "{error:#}");
    }

    fs::copy(root.join("child/first.mp4"), late)?;
    let replaced = EditorOpening::prepare(root, policy, 0, size, &cancellation, |picture| {
        check_picture(picture)?;
        fs::write(
            root.join("child/late.mp4"),
            b"changed after the first picture",
        )?;
        Ok(())
    })
    .err()
    .context("accepted an input replaced before full open")?;
    assert!(format!("{replaced:#}").contains("changed"), "{replaced:#}");

    fs::copy(root.join("child/first.mp4"), root.join("child/late.mp4"))?;
    fs::write(
        root.join("composition.timeline"),
        "composition fps 24/1 size 64x36\n[0,6) V1 child in 2\n[0,1) A1 cue.wav in 999\n",
    )?;
    let audio = EditorOpening::prepare(root, policy, 0, size, &cancellation, check_picture)
        .err()
        .context("accepted a sound trim beyond its source")?;
    assert!(
        format!("{audio:#}").contains("audio trim exceeds"),
        "{audio:#}"
    );

    fs::write(
        root.join("composition.timeline"),
        "composition fps 24/1 size 64x36\n[0,6) V1 child in 2\n[1,2) A1 missing.wav\n",
    )?;
    let missing = EditorOpening::prepare(root, policy, 0, size, &cancellation, |_| {
        anyhow::bail!("published before rejecting a missing timeline source")
    })
    .err()
    .context("accepted an absent source")?;
    let message = format!("{missing:#}");
    assert!(message.contains("line 3: no media file"), "{message}");
    assert!(message.contains("missing.wav"), "{message}");
    Ok(())
}

#[test]
fn opening_a_direct_trim_uses_the_exact_vfr_ordinal() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    write_vfr(&root.join("source.mp4"))?;
    fs::write(
        root.join("composition.timeline"),
        "composition fps 24/1 size 64x36\n[0,6) V1 source.mp4 in 4\n",
    )?;
    let policy = RenderPolicy::Strict;
    let mut full = EditorSession::open_unpresented_with_policy(root, Saving::Manual, policy)?;
    let expected = full.render(0, 0)?;
    // The first kept source frames are 0, 1, and 4 on the 24 Hz project grid.
    assert_eq!(expected.trace.request.source_frame, Some(2));
    EditorOpening::prepare(
        root,
        policy,
        0,
        RenderSize::Native,
        &OpeningCancellation::default(),
        |picture| {
            let picture = picture.context("direct trim had no opening picture")?;
            assert_eq!(picture.trace.request.source_frame, Some(2));
            assert_eq!(picture.rgba, expected.rgba);
            assert_eq!(picture.diagnostics, expected.diagnostics);
            Ok(())
        },
    )?
    .accept(Saving::Manual)?;
    Ok(())
}
