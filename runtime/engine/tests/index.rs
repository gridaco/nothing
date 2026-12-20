use anyhow::Result;
use nothing_engine::{
    AuthoringDocument, Engine, FontReport, FrameRate, Project, export::sample_boundary,
};
use nothing_format::ncf::{frame_time, rate_parts, seconds};
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
};

const HEADER: &str = "composition fps 30000/1001 size 64x36\n";

fn conformance_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../timeline/conformance")
}

fn conformance_index(case: &str) -> PathBuf {
    conformance_root().join(case).join("composition.timeline")
}

#[test]
fn timeline_conformance_reads_signed_and_unversioned_indexes() -> Result<()> {
    for case in ["signature", "legacy-unversioned"] {
        let document = AuthoringDocument::load(&conformance_index(case), None)?;
        let inspection = document.inspection()?;
        assert_eq!(inspection.fps, FrameRate(24, 1), "{case}");
        assert_eq!(document.project.size, [64, 36], "{case}");
        assert_eq!(inspection.duration, 24, "{case}");
        assert_eq!(inspection.placements.len(), 1, "{case}");
        let placement = &inspection.placements[0];
        assert_eq!(placement.track, "V1", "{case}");
        assert_eq!(placement.project, [0, 24], "{case}");
        assert_eq!(placement.inpoint, 0, "{case}");
        assert_eq!(
            placement.definition.as_deref(),
            Some("../card.nothing"),
            "{case}"
        );
    }
    Ok(())
}

#[test]
fn timeline_conformance_rejects_unknown_format_versions() -> Result<()> {
    let entry = conformance_index("unsupported-signature");
    let error = AuthoringDocument::load(&entry, None)
        .err()
        .expect("unknown version must fail");
    assert!(
        format!("{error:#}").contains("line 1: unknown timeline format version \"2.0\""),
        "{error:#}"
    );
    Ok(())
}

#[test]
fn timeline_conformance_reads_quoted_hashes_and_comments() -> Result<()> {
    let document = AuthoringDocument::load(&conformance_index("quoted-hash"), None)?;
    let inspection = document.inspection()?;
    assert_eq!(inspection.placements.len(), 1);
    assert_eq!(
        inspection.placements[0].definition.as_deref(),
        Some("take #2.nothing")
    );
    assert_eq!(inspection.marker_occurrences.len(), 1);
    assert_eq!(
        inspection.marker_occurrences[0].label.as_deref(),
        Some("Take #2")
    );
    Ok(())
}

#[test]
fn timeline_conformance_uses_the_opened_root_name() -> Result<()> {
    for (case, name, child_definition) in [
        ("composition-name", "Opening Titles", "reprise"),
        ("composition-name/unnamed", "unnamed", "../reprise"),
    ] {
        let document = AuthoringDocument::load(&conformance_index(case), None)?;
        let inspection = document.inspection()?;
        assert_eq!(inspection.name, name, "{case}");
        assert_eq!(inspection.placements.len(), 1, "{case}");
        let placement = &inspection.placements[0];
        assert_eq!(placement.name, "reprise", "{case}");
        assert_eq!(placement.path, "V1:reprise@0", "{case}");
        assert_eq!(
            placement.definition.as_deref(),
            Some(child_definition),
            "{case}"
        );
        assert_eq!(placement.children.len(), 1, "{case}");
    }

    let child = AuthoringDocument::load(&conformance_index("composition-name/reprise"), None)?;
    assert_eq!(child.inspection()?.name, r#"Reprise "B" #2"#);
    Ok(())
}

#[test]
fn timeline_conformance_resolves_nested_inpoints() -> Result<()> {
    let document = AuthoringDocument::load(&conformance_index("nested-in-point"), None)?;
    let inspection = document.inspection()?;
    assert_eq!(inspection.duration, 16);
    assert_eq!(inspection.placements.len(), 1);
    let parent = &inspection.placements[0];
    assert_eq!((parent.project, parent.inpoint), ([10, 16], 4));
    assert_eq!(parent.children.len(), 1);
    let leaf = &parent.children[0];
    assert_eq!(
        (leaf.local, leaf.project, leaf.inpoint),
        ([2, 12], [10, 16], 8)
    );

    let scene = document.ncf_source("../card.nothing").expect("card source");
    let authored_rate = scene.frame_rate()?.expect("card frame rate");
    let (numerator, denominator) = rate_parts(&authored_rate)?;
    assert_eq!((numerator, denominator), (30, 1));
    assert_eq!(document.project.shots.len(), 2);
    assert_eq!(document.project.shots[0].duration, 10);
    let shot = &document.project.shots[1];
    assert_eq!(shot.duration, 6);
    let FrameRate(n, d) = document.project.fps;
    assert_eq!(frame_time(shot.inpoint, n, d), seconds("1/3s")?);
    assert_eq!(
        frame_time(shot.inpoint, n, d),
        frame_time(10, numerator, denominator)
    );
    assert_eq!(
        frame_time(shot.inpoint + shot.duration - 1, n, d),
        seconds("13/24s")?
    );
    Ok(())
}

#[test]
fn nested_indexes_check_their_own_signature() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path().join("film");
    let child = root.join("reprise");
    fs::create_dir_all(&child)?;
    fs::copy(
        conformance_index("nested-in-point"),
        root.join("composition.timeline"),
    )?;
    fs::copy(
        conformance_root().join("card.nothing"),
        temp.path().join("card.nothing"),
    )?;
    let child_index = child.join("composition.timeline");
    let original = fs::read_to_string(conformance_index("nested-in-point/reprise"))?;
    let (_, unsigned) = original.split_once('\n').expect("signed nested fixture");
    fs::write(&child_index, unsigned)?;
    assert_eq!(
        AuthoringDocument::load(&root, None)?.inspection()?.duration,
        16
    );

    fs::write(&child_index, format!("#timeline 2.0\n{unsigned}"))?;
    let error = AuthoringDocument::load(&root, None)
        .err()
        .expect("unknown nested version must fail");
    let diagnostic = format!("{error:#}");
    assert!(
        diagnostic.contains("reprise/composition.timeline"),
        "{diagnostic}"
    );
    assert!(
        diagnostic.contains("line 1: unknown timeline format version \"2.0\""),
        "{diagnostic}"
    );
    Ok(())
}

fn index(dir: &Path, header: &str, rows: &str) -> Result<()> {
    fs::create_dir_all(dir)?;
    fs::write(dir.join("composition.timeline"), format!("{header}{rows}"))?;
    Ok(())
}

fn fixtures(dir: &Path) -> Result<()> {
    fs::write(
        dir.join("intro.nothing"),
        r##"<scene background="#000000FF"/>"##,
    )?;
    // These tests inspect routing before opening the media decoder.
    fs::write(dir.join("street.mov"), [])?;
    fs::write(dir.join("music.wav"), [])?;
    Ok(())
}

#[test]
fn font_report_covers_disabled_placements_and_deduplicates_referenced_sources() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    index(
        root,
        HEADER,
        "track V2 off\n[0,2) V1 intro.nothing\n[0,2) V2 child.nothing\n[2,4) V1 intro.nothing\n[2,4) V2 hidden.nothing\n[4,6) V1 nested\n",
    )?;
    index(
        &root.join("nested"),
        HEADER,
        "[0,2) V1 ../intro.nothing\n[2,4) V1 clipped.nothing\n",
    )?;
    fs::write(
        root.join("intro.nothing"),
        r#"<scene frame-rate="24"><sequence href="child.nothing" begin="0s" dur="1s" source-start="0s"/></scene>"#,
    )?;
    for (file, family) in [
        ("child.nothing", "Shared"),
        ("hidden.nothing", "Hidden"),
        ("nested/clipped.nothing", "Clipped"),
    ] {
        fs::write(
            root.join(file),
            format!(
                r#"<scene><shape><text font-family="{family}" font-size="12">1</text></shape></scene>"#
            ),
        )?;
    }
    fs::write(
        root.join("arithmetic.ttf"),
        include_bytes!("../../../ncf/conformance/attached-drawables/arithmetic.ttf"),
    )?;
    let manifest = root.join("ncf-fonts.json");
    fs::write(
        &manifest,
        r#"[{"family":"Arithmetic","weight":400,"path":"arithmetic.ttf"}]"#,
    )?;
    let original = AuthoringDocument::load(root, None)?;
    assert_eq!(&FontReport::load(root)?, original.font_report()?);
    let missing = &original.font_report()?.missing_families;
    assert_eq!(missing.len(), 3);
    assert_eq!(missing[0].family, "Clipped");
    assert_eq!(missing[0].uses.len(), 1);
    assert_eq!(missing[0].uses[0].file, Path::new("nested/clipped.nothing"));
    assert_eq!(missing[1].family, "Hidden");
    assert_eq!(missing[1].uses.len(), 1);
    assert_eq!(missing[1].uses[0].file, Path::new("hidden.nothing"));
    assert_eq!(missing[2].family, "Shared");
    assert_eq!(missing[2].uses.len(), 1);
    assert_eq!(missing[2].uses[0].file, Path::new("child.nothing"));
    assert_eq!(missing[2].uses[0].substitute.as_deref(), Some("Arithmetic"));

    let candidate = AuthoringDocument::load(
        root,
        Some((
            "child.nothing",
            br#"<scene><shape><text font-family="Arithmetic" font-size="12">1</text></shape></scene>"#,
        )),
    )?;
    assert_eq!(candidate.font_report()?.missing_families, missing[..2]);
    assert_eq!(FontReport::load(root)?.missing_families, *missing);

    fs::write(
        &manifest,
        r#"[{"family":"Shared","weight":400,"path":"arithmetic.ttf"}]"#,
    )?;
    let reopened = AuthoringDocument::load(root, None)?;
    let reopened_missing = &reopened.font_report()?.missing_families;
    assert_eq!(reopened_missing.len(), 2);
    assert_eq!(reopened_missing[0].family, "Clipped");
    assert_eq!(reopened_missing[1].family, "Hidden");
    assert_eq!(missing.len(), 3);
    Ok(())
}

#[test]
fn explicit_font_report_works_with_absent_timeline_and_ncf_footage() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    index(root, HEADER, "[0,2) V1 absent.mp4\n[2,4) V1 film\n")?;
    index(&root.join("film"), HEADER, "[0,2) V1 master.nothing\n")?;
    let master = root.join("film/master.nothing");
    fs::write(
        &master,
        r#"<scene width="64" height="36" frame-rate="24">
<sequence href="absent.mp4" begin="0s" dur="1s" source-start="0s"/>
<sequence href="child.nothing" begin="0s" dur="1s" source-start="0s"/>
<shape><rect width="1" height="1"/><fill><paint><image href="absent.png"/></paint></fill></shape>
</scene>"#,
    )?;
    fs::write(
        root.join("film/child.nothing"),
        r#"<scene><shape><text font-family="Missing Example Face" font-size="12">1</text></shape></scene>"#,
    )?;
    fs::write(
        root.join("arithmetic.ttf"),
        include_bytes!("../../../ncf/conformance/attached-drawables/arithmetic.ttf"),
    )?;
    let manifest = r#"[{"family":"Arithmetic","weight":400,"path":"arithmetic.ttf"}]"#;
    fs::write(root.join("ncf-fonts.json"), manifest)?;
    fs::copy(
        root.join("arithmetic.ttf"),
        root.join("film/arithmetic.ttf"),
    )?;
    fs::write(
        root.join("film/ncf-fonts.json"),
        manifest.replace("Arithmetic", "Standalone Arithmetic"),
    )?;

    for (project, child, substitute) in [
        (root, Path::new("film/child.nothing"), "Arithmetic"),
        (
            master.as_path(),
            Path::new("child.nothing"),
            "Standalone Arithmetic",
        ),
    ] {
        assert!(AuthoringDocument::load(project, None).is_err());
        let report = FontReport::load(project)?;
        assert_eq!(report.missing_families.len(), 1);
        let family = &report.missing_families[0];
        assert_eq!(family.family, "Missing Example Face");
        assert_eq!(family.uses.len(), 1);
        assert_eq!(family.uses[0].file, child);
        assert_eq!(family.uses[0].substitute.as_deref(), Some(substitute));
    }
    Ok(())
}

#[test]
fn media_only_composition_ignores_an_unused_font_manifest() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    index(root, HEADER, "[0,2) V1 footage.mp4\n")?;
    fs::write(root.join("footage.mp4"), [])?;
    fs::write(root.join("ncf-fonts.json"), "invalid")?;

    let doc = AuthoringDocument::load(root, None)?;
    assert_eq!(doc.font_report()?, &FontReport::default());
    assert_eq!(FontReport::load(root)?, FontReport::default());
    Ok(())
}

#[test]
fn pending_scene_updates_every_use_without_writing_to_disk() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fixtures(root)?;
    index(
        root,
        HEADER,
        "[0,8) V1 intro.nothing\n[8,10) V1 intro.nothing in 2\n",
    )?;
    let scene = root.join("intro.nothing");
    let saved = fs::read(&scene)?;
    let pending = br##"<scene background="#001122FF"/>"##;
    let doc = AuthoringDocument::load(root, Some(("intro.nothing", pending)))?;
    assert_eq!(doc.detail_ids().collect::<Vec<_>>(), ["intro.nothing"]);
    assert_eq!(
        doc.ncf_source("intro.nothing").unwrap().source().as_bytes(),
        pending
    );
    assert_eq!(doc.project.shots[0].graphics, doc.project.shots[1].graphics);
    assert_eq!(doc.project.shots[1].inpoint, 2);
    assert!(AuthoringDocument::load(root, Some(("street.mov", pending))).is_err());
    assert_eq!(fs::read(scene)?, saved);
    Ok(())
}

#[test]
fn nested_compositions_keep_their_own_index_and_media_offsets() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fixtures(root)?;
    index(
        root,
        HEADER,
        "[0,3) V1 intro.nothing\n[3,10) V1 sequence\n[10,12) V1 intro.nothing\n",
    )?;
    index(
        &root.join("sequence"),
        HEADER,
        "[0,2) V1 ../intro.nothing\n[1,5) A1 ../music.wav in 2\n[2,7) V1 inner\n",
    )?;
    index(
        &root.join("sequence/inner"),
        HEADER,
        "[0,5) V1 ../../street.mov in 4\n",
    )?;
    let document = AuthoringDocument::load(root, None)?;
    let rate = FrameRate(30000, 1001);
    let shot = &document.project.shots[2];
    assert_eq!(
        shot.source.as_deref(),
        Some(root.join("street.mov").as_path())
    );
    assert_eq!((shot.duration, shot.inpoint), (5, 4));
    let audio = &document.project.audio[0];
    assert_eq!(audio.source, root.join("music.wav"));
    assert_eq!(audio.start_sample, sample_boundary(rate, 4)?);
    assert_eq!(
        audio.samples,
        sample_boundary(rate, 8)? - audio.start_sample
    );
    assert_eq!(audio.source_in_sample, sample_boundary(rate, 2)?);
    assert_eq!(
        Project::load(root)?,
        Project::load(&root.join("composition.timeline"))?
    );
    Ok(())
}

#[test]
fn only_current_scene_and_composition_targets_can_open() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fixtures(root)?;
    fs::write(root.join("old.xml"), b"<sequence/>")?;
    fs::write(root.join("old.json"), b"{}")?;
    fs::write(root.join("bad.nothing"), b"<sequence/>")?;
    index(&root.join("part"), HEADER, "[0,4) V1 ../intro.nothing\n")?;
    index(
        &root.join("unlike"),
        "composition fps 24/1 size 64x36\n",
        "[0,4) V1 ../intro.nothing\n",
    )?;
    index(&root.join("loop"), HEADER, "[0,4) V1 ../loop\n")?;
    for (rows, cause) in [
        (
            "[0,4) V1 intro.nothing\n[3,6) V1 street.mov",
            "overlapping V1",
        ),
        (
            "[0,4) V1 part\n  [0,4) V1 intro.nothing",
            "by placing a composition folder",
        ),
        ("[0,6) V1 part", "of a composition that is 4 long"),
        ("[0,4) V2 part", "place it on V1"),
        ("[0,4) V1 unlike", "frame rate and size of the film"),
        ("[0,4) V1 loop", "a composition contains itself"),
        (
            "[0,3) V1 intro.nothing\n  [0,3) CAM wide",
            "by placing a composition folder",
        ),
        ("[0,2) A1 music.wav\n[1,3) A1 music.wav", "overlapping A1"),
        ("[0,3) V1 old", "write the .nothing extension for a scene"),
        (
            "[0,3) V1 old.xml",
            "use a .nothing scene or a composition folder",
        ),
        (
            "[0,3) V1 old.json",
            "use a .nothing scene or a composition folder",
        ),
        (
            "[0,3) V1 bad.nothing",
            "expected an unnamespaced <scene> root",
        ),
        ("[0,3) V1 missing.nothing", "no scene at"),
        ("[0,3) B1 street.mov", "unsupported track"),
        ("[0,3) V02 intro.nothing", "unsupported track"),
        ("[0,3) A0 music.wav", "unsupported track"),
        (
            "[1,5) V3 intro.nothing\n[3,6) V3 intro.nothing",
            "overlapping V3 placements",
        ),
        (
            "[1,5) V2 intro.nothing\n[3,6) V2 intro.nothing",
            "overlapping V2 placements",
        ),
        ("[1,3) V2 street.mov", "a row places a movie on V1"),
        ("[0,3) V1 ../outside", "expected a composition at"),
        ("[0,3) V1 in tro", "optional 'in <frames>'"),
        ("[2,3) A1 music.wav\n[1,2) A1 music.wav", "time-first"),
    ] {
        index(root, HEADER, &format!("{rows}\n"))?;
        let error = Project::load(root).unwrap_err();
        assert!(format!("{error:#}").contains(cause), "{rows}: {error:#}");
    }
    Ok(())
}

#[test]
fn a_nested_and_outer_overlay_share_the_same_scene_definition() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fixtures(root)?;
    let band = root.join("band.nothing");
    let scene = r##"<scene><shape><rect anchor-u="0" anchor-v="0" width="8" height="4"/><fill><paint><solid color="#64140AFF"/></paint></fill></shape></scene>"##;
    fs::write(&band, scene)?;
    index(
        root,
        HEADER,
        "[0,3) V1 intro.nothing\n[1,7) V2 band.nothing\n[3,9) V1 chapter\n",
    )?;
    index(
        &root.join("chapter"),
        HEADER,
        "[0,6) V1 ../intro.nothing\n[2,4) V2 ../band.nothing\n",
    )?;
    let doc = AuthoringDocument::load(root, None)?;
    assert_eq!(
        doc.detail_ids().collect::<Vec<_>>(),
        ["band.nothing", "intro.nothing"]
    );
    assert_eq!(
        doc.detail_files()["band.nothing"],
        Path::new("band.nothing")
    );
    assert_eq!(
        doc.project
            .overlays
            .iter()
            .map(|p| (p.start, p.duration))
            .collect::<Vec<_>>(),
        [(5, 2), (1, 6)],
        "inner V2 paints before outer V2"
    );
    let edited = scene.replace("width=\"8\"", "width=\"12\"");
    let candidate = AuthoringDocument::load(root, Some(("band.nothing", edited.as_bytes())))?;
    assert_eq!(
        candidate.project.overlays[0].graphics,
        candidate.project.overlays[1].graphics
    );
    assert_ne!(
        candidate.project.overlays[0].graphics,
        doc.project.overlays[0].graphics
    );
    assert_eq!(fs::read_to_string(band)?, scene);
    Ok(())
}

#[cfg(target_os = "macos")]
#[test]
fn trimmed_overlay_video_uses_placement_time_for_decode_and_paint() -> Result<()> {
    use std::process::Command;

    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fixtures(root)?;
    let video = root.join("plate.mkv");
    let status = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=64x36:rate=25:duration=2",
            "-c:v",
            "ffv1",
            "-pix_fmt",
            "bgr0",
        ])
        .arg(&video)
        .status()?;
    anyhow::ensure!(status.success(), "ffmpeg could not generate the test plate");
    fs::write(
        root.join("inset.nothing"),
        r#"<scene frame-rate="25"><sequence begin="1f" dur="3f" source-start="0.68s" href="plate.mkv"/></scene>"#,
    )?;
    let header = "composition fps 25/1 size 64x36\n";
    index(root, header, "[0,3) V1 intro.nothing\n[3,12) V1 chapter\n")?;
    index(
        &root.join("chapter"),
        header,
        "[0,4) V1 ../intro.nothing\n[2,7) V2 ../inset.nothing\n[4,9) V1 ../intro.nothing\n",
    )?;
    let mut engine = Engine::new(Project::load(root)?)?;
    let direct: Project = serde_json::from_value(json!({"size":[64,36],"fps":[25,1],
        "shots":[{"source":video,"source_in":17,"duration":3}]}))?;
    let mut expected = Engine::new(direct)?;
    let expected_frames = (0..3)
        .map(|frame| Ok(expected.render(frame)?.rgba))
        .collect::<Result<Vec<_>>>()?;
    assert!(expected_frames.windows(2).all(|pair| pair[0] != pair[1]));
    for frame in [8, 6, 7, 9, 5, 4, 10, 6] {
        let picture = engine.render(frame)?;
        let pose: Vec<_> = picture
            .trace
            .request
            .overlays
            .iter()
            .map(|p| (p.detail.as_str(), p.local_frame))
            .collect();
        let expected_placement = (5..10)
            .contains(&frame)
            .then(|| ("inset.nothing", frame - 5));
        assert_eq!(pose, expected_placement.into_iter().collect::<Vec<_>>());
        if (6..9).contains(&frame) {
            assert!(
                picture.rgba == expected_frames[(frame - 6) as usize],
                "frame {frame}"
            );
        } else {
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

#[cfg(target_os = "macos")]
#[test]
fn gaps_are_black_and_numbered_tracks_stack_and_mix() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fixtures(root)?;
    let header = "composition fps 30/1 size 64x36\n";
    for (name, color) in [("red", "#FF0000FF"), ("blue", "#0000FFFF")] {
        fs::write(
            root.join(format!("{name}.nothing")),
            format!(r#"<scene background="{color}"/>"#),
        )?;
    }
    for (name, color) in [("under", "#00FF00FF"), ("top", "#FFFF00FF")] {
        fs::write(
            root.join(format!("{name}.nothing")),
            format!(
                r#"<scene><shape><rect anchor-u="0" anchor-v="0" offset-x="40" offset-y="8" width="16" height="16"/><fill><paint><solid color="{color}"/></paint></fill></shape></scene>"#
            ),
        )?;
    }
    let rows = "[0,12) V3 top.nothing\n[0,14) A1 music.wav\n[2,6) V1 red.nothing\n[3,9) A2 music.wav\n[4,8) V2 under.nothing\n[8,10) V1 blue.nothing\n";
    index(root, header, rows)?;
    let doc = AuthoringDocument::load(root, None)?;
    assert_eq!(doc.project.duration()?, 14);
    assert_eq!(
        doc.project
            .shots
            .iter()
            .map(|shot| shot.duration)
            .collect::<Vec<_>>(),
        [2, 4, 2, 2, 4]
    );
    assert_eq!(
        doc.project
            .overlays
            .iter()
            .map(|p| p.detail.as_str())
            .collect::<Vec<_>>(),
        ["under.nothing", "top.nothing"]
    );
    assert_eq!(doc.project.audio.len(), 2);
    assert!(doc.inspection()?.placement("A2:music.wav@3").is_some());
    index(
        root,
        header,
        &format!("track V3 off\ntrack A2 off\ntrack V2 on\n{rows}"),
    )?;
    let doc = AuthoringDocument::load(root, None)?;
    assert_eq!(
        doc.project
            .audio
            .iter()
            .map(|clip| clip.enabled)
            .collect::<Vec<_>>(),
        [true, false]
    );
    assert_eq!(doc.root_track_enabled("V3"), Some(false));
    assert_eq!(doc.root_track_enabled("A1"), Some(true));
    for (directives, message) in [
        ("track V1 off\n", "not V1"),
        ("track CAM off\n", "not CAM"),
        ("track V2 off\ntrack V2 on\n", "track V2 is switched twice"),
        (
            "track V2 hidden\n",
            "expected a directive such as 'track V2 off'",
        ),
    ] {
        index(root, header, &format!("{directives}{rows}"))?;
        let Err(error) = AuthoringDocument::load(root, None) else {
            panic!("{directives:?} was accepted");
        };
        assert!(format!("{error:#}").contains(message), "{error:#}");
    }
    // The routing-only audio fixture is omitted before opening a decoder.
    let picture_rows = "[0,12) V3 top.nothing\n[2,6) V1 red.nothing\n[4,8) V2 under.nothing\n[8,10) V1 blue.nothing\n[10,14) V2 under.nothing\n";
    index(root, header, picture_rows)?;
    let mut engine = Engine::new(Project::load(root)?)?;
    let pixel = |picture: &nothing_engine::Frame, x: usize, y: usize| -> [u8; 4] {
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
    index(root, header, &format!("track V3 off\n{picture_rows}"))?;
    let mut engine = Engine::new(Project::load(root)?)?;
    assert_eq!(pixel(&engine.render(3)?, 48, 16), [255, 0, 0, 255]);
    assert_eq!(pixel(&engine.render(5)?, 48, 16), [0, 255, 0, 255]);
    Ok(())
}
