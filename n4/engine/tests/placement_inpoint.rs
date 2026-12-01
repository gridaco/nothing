#![cfg(all(feature = "host-audio", unix))]
//! A placement's in-point shows its content from that frame on. The frames it
//! keeps must be the ones the untrimmed placement shows at the same film frame.

use anyhow::Result;
use n4_engine::AuthoringDocument;
use n4_engine::editor::{EditorCommand, EditorSession, LayerRef};
use std::{fs, sync::Arc};
use tempfile::TempDir;

const HEADER: &str = "composition fps 24/1 size 64x36\n";

/// A dot crosses the frame in ten frames, so every frame of its clock differs.
const SLIDER: &str = r##"<rect y="8" width="6" height="6" fill="#00ff00">
  <animate attributeName="x"><key frame="0" value="0"/><key frame="10" value="50"/></animate>
</rect>"##;

fn film(rows: &str) -> Result<TempDir> {
    let dir = tempfile::tempdir()?;
    let folder = dir.path().to_path_buf();
    fs::create_dir_all(&folder)?;
    fs::write(
        dir.path().join("composition.timeline"),
        format!("{HEADER}{rows}"),
    )?;
    fs::write(
        folder.join("plate.xml"),
        r##"<sequence background="#101010"/>"##,
    )?;
    fs::write(
        folder.join("slider.xml"),
        format!("<sequence>{SLIDER}</sequence>"),
    )?;
    // The shot zooms in on a camera cut while its own dot moves.
    fs::write(
        folder.join("shot.xml"),
        format!(
            r##"<sequence background="#202040" camera="wide"><camera id="wide"/><camera id="close" center-x="32" center-y="18" zoom="2"/>{SLIDER}</sequence>"##
        ),
    )?;
    fs::write(
        folder.join("cue.json"),
        r#"{"source":"tone.wav","source_in_sample":500}"#,
    )?;
    fs::write(dir.path().join("tone.wav"), "pcm")?;
    Ok(dir)
}

fn frames(rows: &str, range: std::ops::Range<u32>) -> Result<Vec<Arc<Vec<u8>>>> {
    let dir = film(rows)?;
    let mut session = EditorSession::open(&dir.path().join("composition.timeline"))?;
    range
        .map(|frame| Ok(session.render(0, frame)?.rgba))
        .collect()
}

#[test]
fn an_overlay_with_an_in_point_keeps_the_frames_of_the_untrimmed_one() -> Result<()> {
    let whole = frames("[0,12) V1 plate\n[2,10) V2 slider\n", 0..12)?;
    let trimmed = frames("[0,12) V1 plate\n[5,10) V2 slider in 3\n", 0..12)?;
    // Where it still shows, every frame is the same picture.
    assert_eq!(trimmed[5..10], whole[5..10]);
    // The three frames cut from its front show the bare plate, as after its end.
    for frame in 2..5 {
        assert_eq!(trimmed[frame], whole[11]);
        assert_ne!(trimmed[frame], whole[frame]);
    }
    // Without the in-point the same row would restart the animation.
    let restarted = frames("[0,12) V1 plate\n[5,10) V2 slider\n", 5..6)?;
    assert_ne!(restarted[0], whole[5]);
    Ok(())
}

#[test]
fn a_shot_with_an_in_point_keeps_its_artwork_clock_and_its_camera_cuts_stay_in_placement_frames()
-> Result<()> {
    let whole = frames(
        "[0,10) V1 shot\n  [0,6) CAM wide\n  [6,10) CAM close\n",
        0..10,
    )?;
    // The same shot behind a four-frame plate. Its cut is still at film frame 6:
    // two frames into the placement.
    let trimmed = frames(
        "[0,4) V1 plate\n[4,10) V1 shot in 4\n  [0,2) CAM wide\n  [2,6) CAM close\n",
        0..10,
    )?;
    assert_eq!(trimmed[4..10], whole[4..10]);
    assert_ne!(whole[5], whole[6], "the camera cut changes the picture");
    assert_ne!(trimmed[3], whole[3]);
    Ok(())
}

#[test]
fn a_sound_reads_on_from_its_detail_and_the_inspection_reports_each_in_point() -> Result<()> {
    let dir = film("[0,12) V1 plate in 2\n[0,6) A1 cue in 4\n[2,10) V2 slider in 3\n")?;
    let doc = AuthoringDocument::load(dir.path(), None)?;
    // Four frames at 24 fps are 8000 samples of a 48 kHz mix.
    assert_eq!(doc.project.audio[0].source_in_sample, 500 + 8000);
    assert_eq!(doc.project.shots[0].inpoint, 2);
    assert_eq!(doc.project.overlays[0].inpoint, 3);
    let inspection = serde_json::to_value(doc.inspection()?)?;
    let placements = inspection["placements"].as_array().unwrap();
    let ins: Vec<_> = placements
        .iter()
        .map(|p| (p["path"].as_str().unwrap(), p["in"].as_u64()))
        .collect();
    assert_eq!(
        ins,
        [
            ("V1:plate@0", Some(2)),
            ("A1:cue@0", Some(4)),
            ("V2:slider@2", Some(3))
        ]
    );
    let plain = film("[0,12) V1 plate\n")?;
    let plain = serde_json::to_value(AuthoringDocument::load(plain.path(), None)?.inspection()?)?;
    assert!(plain["placements"][0].get("in").is_none());

    for (rows, reason) in [
        ("[0,12) V1 plate in\n", "optional 'in <frames>'"),
        ("[0,12) V1 plate in x\n", "frame count after 'in'"),
        ("[0,12) V1 plate from 2\n", "optional 'in <frames>'"),
        (
            "[0,12) V1 shot\n  [0,12) CAM wide in 1\n",
            "camera cut does not take an in-point",
        ),
    ] {
        let dir = film(rows)?;
        let Err(error) = AuthoringDocument::load(dir.path(), None) else {
            panic!("{rows} should not load");
        };
        assert!(format!("{error:#}").contains(reason), "{rows}: {error:#}");
    }
    Ok(())
}

/// The outline of a selected layer is drawn where the painter draws the layer.
#[test]
fn the_outline_of_a_layer_follows_the_in_point_of_its_placement() -> Result<()> {
    let dir = film("[0,12) V1 plate\n[5,10) V2 slider in 3\n[12,20) V1 shot in 4\n")?;
    let mut session = EditorSession::open(&dir.path().join("composition.timeline"))?;
    for (occurrence, frame) in [("V2:slider@5", 7), ("V1:shot@12", 14)] {
        let picture = session.render(0, frame)?;
        let green: Vec<[u32; 2]> = (0..36)
            .flat_map(|y| (0..64).map(move |x| [x, y]))
            .filter(|&[x, y]| {
                let at = (4 * (y * 64 + x)) as usize;
                picture.rgba[at..at + 3] == [0, 255, 0]
            })
            .collect();
        assert!(!green.is_empty(), "{occurrence} paints its dot");
        let geometry = session.dispatch(EditorCommand::LayerGeometry {
            revision: 0,
            frame,
            layer: LayerRef {
                occurrence: occurrence.into(),
                layers: vec![0],
            },
        })?;
        let quad: Vec<[f64; 2]> = serde_json::from_value(geometry["compositionQuad"].clone())?;
        for axis in 0..2 {
            let low = quad.iter().map(|p| p[axis]).fold(f64::INFINITY, f64::min);
            let high = quad
                .iter()
                .map(|p| p[axis])
                .fold(f64::NEG_INFINITY, f64::max);
            let first = green.iter().map(|p| p[axis]).min().unwrap();
            let last = green.iter().map(|p| p[axis]).max().unwrap() + 1;
            assert!(
                (low - f64::from(first)).abs() <= 1. && (high - f64::from(last)).abs() <= 1.,
                "{occurrence} axis {axis}: outline {low}..{high}, paint {first}..{last}"
            );
        }
    }
    Ok(())
}
