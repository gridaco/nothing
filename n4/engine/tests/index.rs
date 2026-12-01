use anyhow::Result;
use n4_engine::{
    AuthoringDocument, Engine, FrameRate, Project, export::sample_boundary, session::Session,
};
use serde_json::json;
use std::{fs, path::Path};

const HEADER: &str = "composition fps 30000/1001 size 64x36\n";

/// A composition folder beside the given index, which places files from above it.
fn nest(dir: &Path, name: &str, header: &str, rows: &str) -> Result<()> {
    fs::create_dir_all(dir.join(name))?;
    fs::write(
        dir.join(name).join("composition.timeline"),
        format!("{header}{rows}"),
    )?;
    Ok(())
}

fn fixtures(dir: &Path) -> Result<()> {
    let details = dir;
    fs::write(
        details.join("intro.json"),
        r#"{"name":"Intro","background":{"color":[0,0,0]}}"#,
    )?;
    fs::write(
        details.join("street.json"),
        r#"{"name":"Street","source":"assets/street.mov","source_in":4}"#,
    )?;
    fs::write(
        details.join("music.json"),
        r#"{"source":"assets/music.wav","source_in_sample":19,"gain":0.75}"#,
    )?;
    Ok(())
}

#[test]
fn pending_detail_validates_every_placement_without_touching_the_saved_cut() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fixtures(root)?;
    fs::write(
        root.join("composition.timeline"),
        format!("{HEADER}[0,8) V1 intro\n[8,10) V1 intro\n"),
    )?;
    let detail = root.join("intro.json");
    let saved = fs::read(&detail)?;
    let pending = br#"{"name":"Candidate","background":{"color":[0,0,0]}}"#;
    let doc = AuthoringDocument::load(root, Some(("intro", pending)))?;
    assert_eq!(doc.detail_ids().collect::<Vec<_>>(), ["intro"]);
    assert!(
        doc.project
            .shots
            .iter()
            .all(|s| s.name.as_deref() == Some("Candidate"))
    );
    // Artwork written for the eight-frame use is cut by the two-frame one, and reported.
    let longer = br#"{"background":{"color":[0,0,0]},"graphics":[{"span":[0,4],"content":{"type":"image","source":"a.png"}}]}"#;
    assert_eq!(
        AuthoringDocument::load(root, Some(("intro", longer)))?.cut_artwork()?,
        ["V1:intro@8: layer 0 is timed to frame 4 and the placement ends at frame 2"]
    );
    assert!(doc.cut_artwork()?.is_empty());
    assert!(AuthoringDocument::load(root, Some(("street", pending))).is_err());
    assert_eq!(fs::read(&detail)?, saved);
    Ok(())
}

#[test]
fn nested_v1_and_scoped_audio_resolve_to_the_same_native_edit() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fixtures(root)?;
    let master = root.join("composition.timeline");
    fs::write(
        &master,
        format!(
            "{HEADER}# Opening then street scene\n\
[0,3) V1 intro\n[3,10) V1 sequence\n\
[10,12) V1 intro # Same artwork, another placement\n"
        ),
    )?;
    // Two levels of edit inside the edit, each a folder that places the film's files.
    nest(
        root,
        "sequence",
        HEADER,
        "[0,2) V1 ../intro\n[1,5) A1 ../music\n[2,7) V1 inner\n",
    )?;
    nest(
        &root.join("sequence"),
        "inner",
        HEADER,
        "[0,5) V1 ../../street\n",
    )?;
    let rate = FrameRate(30000, 1001);
    let a = sample_boundary(rate, 4)?;
    let b = sample_boundary(rate, 8)?;
    let legacy = root.join("whole.json");
    let background = json!({"color":[0,0,0]});
    fs::write(
        &legacy,
        serde_json::to_vec(&json!({
            "size":[64,36],"fps":[30000,1001],"shots":[
                {"name":"Intro","duration":3,"background":background},
                {"name":"Intro","duration":2,"background":background},
                {"name":"Street","duration":5,"source":"assets/street.mov","source_in":4},
                {"name":"Intro","duration":2,"background":background}
            ],"audio":[{"source":"assets/music.wav","source_in_sample":19,"gain":0.75,"start_sample":a,"samples":b-a}]
        }))?,
    )?;
    assert_eq!(Project::load(&master)?, Project::load(&legacy)?);
    assert_eq!(Project::load(root)?, Project::load(&master)?);
    let original = fs::read(&master)?;
    let session = Session::open(&master)
        .err()
        .expect("a film of text files must decline before a save");
    assert!(session.to_string().contains("edit its index"));
    assert!(
        Session::open(root)
            .err()
            .unwrap()
            .to_string()
            .contains("edit its index")
    );
    assert_eq!(fs::read(master)?, original);
    fs::remove_file(root.join("composition.timeline"))?;
    let failure = Project::load(root).unwrap_err();
    assert!(failure.to_string().contains("composition.timeline"));
    Ok(())
}

#[test]
fn rejects_unrepresentable_edits_and_details_that_shadow_master_timing() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fixtures(root)?;
    fs::write(root.join("overlay.json"), r#"{"graphics":[]}"#)?;
    let master = root.join("composition.timeline");
    nest(root, "part", HEADER, "[0,4) V1 ../intro\n")?;
    nest(
        root,
        "unlike",
        "composition fps 24/1 size 64x36\n",
        "[0,4) V1 ../intro\n",
    )?;
    nest(root, "loop", HEADER, "[0,4) V1 ../loop\n")?;
    for (rows, cause) in [
        ("[0,4) V1 intro\n[3,6) V1 street", "overlapping V1"),
        (
            "[0,4) V1 part\n  [0,4) V1 intro",
            "by placing a composition folder",
        ),
        ("[0,6) V1 part", "of a composition that is 4 long"),
        (
            "[0,4) V1 intro\n[0,4) V2 part",
            "a composition is placed on V1",
        ),
        ("[0,4) V1 unlike", "frame rate and size of the film"),
        ("[0,4) V1 loop", "a composition contains itself"),
        (
            "[0,3) V1 intro\n  [0,3) CAM wide\n    [0,3) CAM wide",
            "a camera cut is indented under its V1 row",
        ),
        (
            "[0,3) V1 intro\n[0,2) A1 music\n[1,3) A1 music",
            "overlapping A1",
        ),
        ("[0,3) V1 film", "nothing to place at"),
        ("[0,3) V1 intro\n[0,3) B1 street", "unsupported track"),
        ("[0,3) V1 intro\n[0,3) V02 overlay", "unsupported track"),
        ("[0,3) V1 intro\n[0,3) A0 music", "unsupported track"),
        (
            "[0,7) V1 intro\n[1,5) V3 overlay\n[3,6) V3 overlay",
            "line 4: overlapping V3 placements",
        ),
        (
            "[0,7) V1 intro\n[1,5) V2 overlay\n[3,6) V2 overlay",
            "line 4: overlapping V2 placements",
        ),
        (
            "[0,3) V1 intro\n[1,3) V2 intro",
            "placed on two kinds of track",
        ),
        ("[0,3) V1 intro\n[1,3) V2 street", "unknown field"),
        ("[0,3) V1 ../outside", "nothing to place at"),
        ("[0,3) V1 in tro", "optional 'in <frames>'"),
        ("[0,3) V1 intro.json", "invalid name"),
        (
            "[0,4) V1 intro\n[2,3) A1 music\n[1,2) A1 music",
            "time-first",
        ),
        (
            "[0,3) V1 missing",
            "expected composition.timeline in that folder",
        ),
    ] {
        fs::write(&master, format!("{HEADER}{rows}\n"))?;
        let error = Project::load(&master).unwrap_err();
        assert!(format!("{error:#}").contains(cause), "{error:#}");
    }
    for (name, payload, track, cause) in [
        (
            "intro",
            r#"{"duration":7}"#,
            "V1",
            "duration belongs to the row",
        ),
        ("intro", r#"{"shots":[]}"#, "V1", "unknown field"),
        (
            "music",
            r#"{"start_sample":6}"#,
            "A1",
            "start_sample belongs to the row",
        ),
        (
            "music",
            r#"{"samples":3}"#,
            "A1",
            "samples belongs to the row",
        ),
    ] {
        fs::write(root.join(format!("{name}.json")), payload)?;
        // A sound needs a picture to play under.
        let picture = if track == "A1" {
            fs::write(
                root.join("intro.json"),
                r#"{"background":{"color":[0,0,0]}}"#,
            )?;
            "[0,3) V1 intro\n"
        } else {
            ""
        };
        fs::write(&master, format!("{HEADER}{picture}[0,3) {track} {name}\n"))?;
        let error = Project::load(&master).unwrap_err();
        assert!(format!("{error:#}").contains(cause), "{error:#}");
    }
    Ok(())
}

#[test]
fn nested_graphics_details_share_the_native_index_and_validate_each_placement() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fixtures(root)?;
    let detail = root.join("band.json");
    let layer = json!({"name":"stripe", "content":{"type":"path",
        "d":"M0 0H8V4H0Z", "fill":[100,20,10,255]}});
    let document = json!({"graphics":[layer]});
    fs::write(&detail, serde_json::to_vec(&document)?)?;
    fs::write(
        root.join("composition.timeline"),
        format!("{HEADER}[0,3) V1 intro\n[1,7) V2 band\n[3,9) V1 chapter\n"),
    )?;
    nest(
        root,
        "chapter",
        HEADER,
        "[0,6) V1 ../intro\n[2,4) V2 ../band\n",
    )?;
    let accepted = AuthoringDocument::load(root, None)?;
    assert_eq!(accepted.detail_ids().collect::<Vec<_>>(), ["band", "intro"]);
    assert_eq!(
        accepted
            .layer("band", &["stripe".to_string()])?
            .name
            .as_deref(),
        Some("stripe")
    );
    let extents: Vec<_> = accepted
        .project
        .overlays
        .iter()
        .map(|p| (p.start, p.duration))
        .collect();
    assert_eq!(extents, [(5, 2), (1, 6)], "inner V2 paints before outer V2");
    let mut candidate = document.clone();
    candidate["graphics"][0]["span"] = json!([0, 3]);
    let bytes = serde_json::to_vec(&candidate)?;
    let cut = AuthoringDocument::load(root, Some(("band", &bytes)))?.cut_artwork()?;
    assert_eq!(cut.len(), 1, "{cut:?}");
    assert!(cut[0].ends_with("stripe is timed to frame 3 and the placement ends at frame 2"));
    candidate["graphics"][0]["span"] = json!([0, 2]);
    candidate["graphics"][0]["name"] = json!("wide stripe");
    let bytes = serde_json::to_vec(&candidate)?;
    let changed = AuthoringDocument::load(root, Some(("band", &bytes)))?;
    assert!(
        changed
            .project
            .overlays
            .iter()
            .all(|p| p.graphics[0].name.as_deref() == Some("wide stripe"))
    );
    assert_eq!(fs::read(detail)?, serde_json::to_vec(&document)?);
    Ok(())
}

#[test]
fn trimmed_overlay_video_uses_placement_time_for_decode_and_paint() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fixtures(root)?;
    let video =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/video/numbered.generated.mkv");
    fs::copy(&video, root.join("plate.mkv"))?;
    fs::write(
        root.join("inset.xml"),
        r#"<sequence><video name="insert" source="plate.mkv" size="64 36"
           start="1" duration="3" source-in="17"/></sequence>"#,
    )?;
    fs::write(
        root.join("composition.timeline"),
        "composition fps 30/1 size 64x36\n[0,3) V1 intro\n[3,12) V1 chapter\n",
    )?;
    nest(
        root,
        "chapter",
        "composition fps 30/1 size 64x36\n",
        "[0,4) V1 ../intro\n[2,7) V2 ../inset\n[4,9) V1 ../intro\n",
    )?;
    let mut engine = Engine::new(Project::load(root)?)?;
    let direct: Project = serde_json::from_value(json!({"size":[64,36],"fps":[30,1],
        "shots":[{"source":video,"source_in":17,"duration":3}]}))?;
    let mut expected = Engine::new(direct)?;
    for frame in [8, 6, 7, 9, 5, 4, 10, 6] {
        let picture = engine.render(frame)?;
        let pose: Vec<_> = picture
            .trace
            .request
            .overlays
            .iter()
            .map(|p| (p.detail.as_str(), p.local_frame))
            .collect();
        let expected_placement = (5..10).contains(&frame).then(|| ("inset", frame - 5));
        assert_eq!(pose, expected_placement.into_iter().collect::<Vec<_>>());
        let ordinals: Vec<_> = picture
            .trace
            .request
            .video_layers
            .iter()
            .map(|v| v.source_frame)
            .collect();
        if (6..9).contains(&frame) {
            assert_eq!(ordinals, [17 + frame - 6]);
            assert_eq!(picture.rgba, expected.render(frame - 6)?.rgba);
        } else {
            assert!(ordinals.is_empty());
            assert!(
                picture
                    .rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|px| *px == [0, 0, 0, 255])
            );
        }
    }
    Ok(())
}

#[test]
fn xml_definition_has_one_source_and_uses_the_same_placement_clock() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let seq = root;
    fs::write(
        root.join("composition.timeline"),
        format!("{HEADER}[0,8) V1 shot\n[2,6) V2 card\n"),
    )?;
    fs::write(
        seq.join("shot.xml"),
        r##"<sequence background="#123456"/>"##,
    )?;
    let xml = br#"<sequence><rect name="Card" width="16" height="12" corner-radius="4 3 2 1"/></sequence>"#;
    fs::write(seq.join("card.xml"), xml)?;
    let doc = AuthoringDocument::load(root, None)?;
    assert_eq!(doc.detail_files()["card"], Path::new("card.xml"));
    let overlay = &doc.project.overlays[0];
    assert_eq!((overlay.start, overlay.duration), (2, 4));
    let override_xml = br#"<sequence><rect name="Card" width="24" height="12"/></sequence>"#;
    let pending = AuthoringDocument::load(root, Some(("card", override_xml)))?;
    assert_eq!(
        pending.detail_value("card")?["graphics"][0]["content"]["width"].as_f64(),
        Some(24.)
    );
    assert_eq!(fs::read(seq.join("card.xml"))?, xml);
    let media = br#"<sequence name="Interview" source="camera.mp4" source-in="5" />"#;
    let edited = AuthoringDocument::load(root, Some(("shot", media)))?;
    assert_eq!(
        edited.project.shots[0].source,
        Some(root.join("camera.mp4"))
    );
    assert_eq!(edited.project.shots[0].source_in, 5);
    assert_eq!(edited.project.shots[0].duration, 8);
    fs::write(seq.join("card.json"), b"{}")?;
    let ambiguous = Project::load(root).unwrap_err();
    assert!(format!("{ambiguous:#}").contains("ambiguous detail card"));
    Ok(())
}

#[test]
fn gaps_are_black_and_numbered_tracks_stack_and_mix() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fixtures(root)?;
    let header = "composition fps 30/1 size 64x36\n";
    for (name, color, fill) in [("red", "#ff0000", ""), ("blue", "#0000ff", "")] {
        fs::write(
            root.join(format!("{name}.xml")),
            format!(r#"<sequence background="{color}">{fill}</sequence>"#),
        )?;
    }
    // Two overlays cover the same corner. The higher track paints last.
    for (name, color) in [("under", "#00ff00"), ("top", "#ffff00")] {
        fs::write(
            root.join(format!("{name}.xml")),
            format!(
                r#"<sequence><rect x="40" y="8" width="16" height="16" fill="{color}"/></sequence>"#
            ),
        )?;
    }
    fs::write(
        root.join("composition.timeline"),
        format!(
            "{header}[0,12) V3 top\n[0,14) A1 music\n[2,6) V1 red\n[3,9) A2 music\n[4,8) V2 under\n[8,10) V1 blue\n"
        ),
    )?;
    let document = AuthoringDocument::load(root, None)?;
    let project = &document.project;
    // The film is as long as its longest track. Black fills the picture between the shots.
    assert_eq!(project.duration()?, 14);
    let lengths: Vec<_> = project.shots.iter().map(|shot| shot.duration).collect();
    assert_eq!(lengths, [2, 4, 2, 2, 4]);
    let overlays: Vec<_> = project
        .overlays
        .iter()
        .map(|overlay| overlay.detail.as_str())
        .collect();
    assert_eq!(overlays, ["under", "top"]);
    assert_eq!(project.audio.len(), 2);
    let inspection = document.inspection()?;
    assert_eq!(inspection.duration, 14);
    assert!(
        inspection.placement("V3:top@0").is_some() && inspection.placement("A2:music@3").is_some()
    );

    // The sound has no file here, so render the picture alone.
    fs::write(
        root.join("composition.timeline"),
        format!(
            "{header}[0,12) V3 top\n[2,6) V1 red\n[4,8) V2 under\n[8,10) V1 blue\n[10,14) V2 under\n"
        ),
    )?;
    let mut engine = Engine::new(Project::load(root)?)?;
    let pixel = |picture: &n4_engine::Frame, x: usize, y: usize| -> [u8; 4] {
        let at = (y * 64 + x) * 4;
        picture.rgba[at..at + 4].try_into().unwrap()
    };
    for (frame, base, corner) in [
        (0, [0, 0, 0, 255], [255, 255, 0, 255]),
        (3, [255, 0, 0, 255], [255, 255, 0, 255]),
        (5, [255, 0, 0, 255], [255, 255, 0, 255]),
        (7, [0, 0, 0, 255], [255, 255, 0, 255]),
        (9, [0, 0, 255, 255], [255, 255, 0, 255]),
        (12, [0, 0, 0, 255], [0, 255, 0, 255]),
    ] {
        let picture = engine.render(frame)?;
        assert_eq!(pixel(&picture, 4, 4), base, "frame {frame}");
        assert_eq!(pixel(&picture, 48, 16), corner, "frame {frame}");
    }

    // Any overlay or sound track has a switch. A track that is off keeps its rows.
    let rows = "[0,12) V3 top\n[0,14) A1 music\n[2,6) V1 red\n[3,9) A2 music\n[4,8) V2 under\n";
    fs::write(
        root.join("composition.timeline"),
        format!("{header}track V3 off\ntrack A2 off\ntrack V2 on\n{rows}"),
    )?;
    let document = AuthoringDocument::load(root, None)?;
    let inspection = document.inspection()?;
    for (path, enabled) in [
        ("V3:top@0", false),
        ("V2:under@4", true),
        ("A1:music@0", true),
        ("A2:music@3", false),
    ] {
        assert_eq!(
            inspection.placement(path).unwrap().enabled,
            enabled,
            "{path}"
        );
    }
    let heard: Vec<_> = document
        .project
        .audio
        .iter()
        .map(|clip| clip.enabled)
        .collect();
    assert_eq!(heard, [true, false]);
    assert_eq!(document.root_track_enabled("V3"), Some(false));
    assert_eq!(document.root_track_enabled("A1"), Some(true));
    // With the top track off, the overlay beneath it shows.
    fs::write(
        root.join("composition.timeline"),
        format!("{header}track V3 off\n[0,12) V3 top\n[2,6) V1 red\n[4,8) V2 under\n"),
    )?;
    let mut engine = Engine::new(Project::load(root)?)?;
    assert_eq!(pixel(&engine.render(3)?, 48, 16), [255, 0, 0, 255]);
    assert_eq!(pixel(&engine.render(5)?, 48, 16), [0, 255, 0, 255]);
    for (directives, message) in [
        ("track V1 off\n", "not V1"),
        ("track CAM off\n", "not CAM"),
        ("track V2 off\ntrack V2 on\n", "track V2 is switched twice"),
        (
            "track V2 hidden\n",
            "expected a directive such as 'track V2 off'",
        ),
    ] {
        fs::write(
            root.join("composition.timeline"),
            format!("{header}{directives}{rows}"),
        )?;
        let Err(error) = AuthoringDocument::load(root, None) else {
            panic!("{directives:?} was accepted");
        };
        assert!(format!("{error:#}").contains(message), "{error:#}");
    }
    Ok(())
}
