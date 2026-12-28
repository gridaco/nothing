use anyhow::Result;
use nothing_engine::{
    AuthoringDocument, FrameRate, graphics::Graphic, project_watch::ProjectInputs,
};
#[cfg(target_os = "macos")]
use nothing_engine::{Engine, Project};
use nothing_format::index::rewrite_row;
use std::fs;

#[test]
fn a_nothing_definition_is_shared_across_picture_tracks_without_sharing_their_trims() -> Result<()>
{
    let project = tempfile::tempdir()?;
    let root = project.path();
    let index = root.join("composition.timeline");
    let timeline = concat!(
        "composition fps 30000/1001 size 64x36\n",
        "[0,4) V1 card.nothing in 1 # opening\n",
        "[4,10) V2 card.nothing in 3 # later\n",
    );
    fs::write(&index, timeline)?;
    let card = root.join("card.nothing");
    let saved = r##"<scene width="64" height="36" frame-rate="24">
  <!-- Decoration -->
  <sequence begin="1f" dur="1/3s" source-start="0s">
    <shape label="Rule"><rect anchor-u='0' anchor-v='0' width='12' height="4"/>
      <fill><paint><solid color="#FF0000FF"/></paint></fill>
    </shape>
  </sequence>
</scene>"##;
    fs::write(&card, saved)?;

    let original = AuthoringDocument::load(root, None)?;
    let source = original.ncf_source("card.nothing").unwrap();
    assert_eq!(source.source(), saved);
    let inspection = original.inspection()?;
    assert_eq!(inspection.definitions.len(), 1);
    let users = &inspection.placements;
    assert_eq!(users[0].definition, users[1].definition);
    assert_eq!([users[0].inpoint, users[1].inpoint], [1, 3]);
    let standalone = AuthoringDocument::load_at_rate(&card, FrameRate(30_000, 1001))?;
    let source_extent = inspection.definitions["card.nothing"].source_duration;
    assert_eq!(source_extent, Some(12));
    assert_eq!(source_extent, Some(standalone.inspection()?.duration));
    assert_eq!(inspection.definitions["card.nothing"].duration, None);
    assert_eq!(
        serde_json::to_value(&inspection.definitions["card.nothing"])?["sourceDuration"],
        12
    );

    let changed = saved.replace("width='12'", "width='16'");
    let pending = AuthoringDocument::load(root, Some(("card.nothing", changed.as_bytes())))?;
    let shot = &pending.project.shots[0].graphic;
    let overlay = pending.project.overlays[0].scene.clone();
    assert_eq!(shot, &Some(Graphic::Scene(overlay)));
    assert_ne!(shot, &original.project.shots[0].graphic);
    assert_eq!(
        pending.ncf_source("card.nothing").unwrap().source(),
        changed
    );
    assert_eq!(fs::read_to_string(&card)?, saved);

    let row = timeline.lines().last().unwrap();
    let trimmed = timeline.replace(row, &rewrite_row(row, [5, 10], None, 4)?);
    let (accepted, _) = ProjectInputs::load_with_index(root, trimmed.as_bytes())?;
    let after = accepted.inspection()?;
    assert_eq!(after.placements[0].project, [0, 4]);
    assert_eq!(after.placements[0].inpoint, 1);
    assert_eq!(after.placements[1].project, [5, 10]);
    assert_eq!(after.placements[1].inpoint, 4);
    assert_eq!(
        after.definitions["card.nothing"].source_duration,
        source_extent
    );
    assert_eq!(accepted.ncf_source("card.nothing").unwrap().source(), saved);
    assert_eq!(fs::read_to_string(&index)?, timeline);
    Ok(())
}

#[test]
#[cfg(target_os = "macos")]
fn wrapped_caption_uses_project_font_bytes_after_relocation() -> Result<()> {
    let workspace = tempfile::tempdir()?;
    let root = workspace.path().join("original");
    fs::create_dir_all(root.join("art"))?;
    fs::create_dir(root.join("project-fonts"))?;
    fs::write(
        root.join("project-fonts/arithmetic.ttf"),
        include_bytes!("../../../ncf/conformance/attached-drawables/arithmetic.ttf"),
    )?;
    fs::write(
        root.join("ncf-fonts.json"),
        r#"[{"family":"NCF Arithmetic","weight":400,"path":"project-fonts/arithmetic.ttf"}]"#,
    )?;
    fs::write(
        root.join("composition.timeline"),
        "composition fps 30000/1001 size 40x32\n[0,5) V1 art/caption.nothing in 1\n",
    )?;
    fs::write(
        root.join("art/caption.nothing"),
        r##"<scene width="40" height="32" frame-rate="24" background="#FFFFFFFF">
  <sequence begin="2f" dur="1/12s" source-start="0s">
    <shape>
      <text x="2" y="10" font-family="NCF Arithmetic" font-size="10" inline-size="13" line-height="12">AB CD</text>
      <fill><paint><solid color="#000000FF"/></paint></fill>
    </shape>
  </sequence>
</scene>"##,
    )?;

    // The caption is active on [1/12, 1/6) seconds on its authored 24 fps clock.
    // The placement starts 1001/30000 seconds into the artwork, so it appears
    // on frames 2 and 3 of the 30000/1001 film and ends before frame 4.
    let mut engine = Engine::new(Project::load(&root)?)?;
    let frames = [4, 0, 2, 1, 3];
    let pixels = frames.map(|frame| engine.render(frame).map(|picture| picture.rgba));
    let pixels = pixels.into_iter().collect::<Result<Vec<_>>>()?;
    let pixel = |rgba: &[u8], x: usize, y: usize| -> [u8; 4] {
        rgba[(40 * y + x) * 4..][..4].try_into().unwrap()
    };
    for (frame, rgba) in frames.into_iter().zip(&pixels) {
        let ink = if (2..4).contains(&frame) {
            [0, 0, 0, 255]
        } else {
            [255; 4]
        };
        assert_eq!(pixel(rgba, 4, 6), ink, "first line at frame {frame}");
        assert_eq!(pixel(rgba, 4, 18), ink, "second line at frame {frame}");
        assert_eq!(
            pixel(rgba, 22, 6),
            [255; 4],
            "after first word at frame {frame}"
        );
    }
    drop(engine);

    let relocated = workspace.path().join("moved-project");
    fs::rename(&root, &relocated)?;
    let mut reopened = Engine::new(Project::load(&relocated)?)?;
    for (frame, rgba) in frames.into_iter().zip(pixels) {
        assert_eq!(
            reopened.render(frame)?.rgba,
            rgba,
            "after moving frame {frame}"
        );
    }
    drop(reopened);

    fs::write(relocated.join("ncf-fonts.json"), "[]")?;
    let failure = Project::load(&relocated)
        .and_then(Engine::new)
        .and_then(|mut engine| engine.render(2))
        .err()
        .expect("an empty pinned collection cannot lay out NCF text");
    let diagnostic = format!("{failure:#}");
    assert!(diagnostic.contains("caption.nothing") && diagnostic.contains("<text>"));
    assert!(diagnostic.contains("empty font environment for \"NCF Arithmetic\" at weight 400"));
    Ok(())
}

#[test]
#[cfg(all(target_os = "macos", feature = "host-audio"))]
fn the_media_library_places_an_existing_nothing_source_on_a_picture_track() -> Result<()> {
    use nothing_engine::editor::{EditorCommand, EditorSession};
    use serde_json::{Value, json};

    let project = tempfile::tempdir()?;
    let root = project.path();
    fs::create_dir(root.join("art"))?;
    fs::write(
        root.join("composition.timeline"),
        "composition fps 30/1 size 40x32\n[0,5) V1 base.nothing\n",
    )?;
    fs::write(
        root.join("base.nothing"),
        r##"<scene background="#FFFFFFFF"/>"##,
    )?;
    let source = "art/Title #1.nothing";
    let artwork = r##"<scene frame-rate="24">
    <sequence begin="0s" dur="2f" source-start="0s">
      <shape><rect anchor-u="0" anchor-v="0" width="8" height="8"/><fill><paint><solid color="#000000FF"/></paint></fill></shape>
    </sequence>
  </scene>"##;
    fs::write(root.join(source), artwork)?;

    let mut editor = EditorSession::open(root)?;
    let mut send = |mut request: Value| -> Result<Value> {
        request["revision"] = editor.state().revision.into();
        let command: EditorCommand = serde_json::from_value(request)?;
        Ok(editor.dispatch(command)?)
    };
    let listed = send(json!({"op": "listMedia"}))?;
    let title = listed["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["source"] == source)
        .unwrap();
    assert_eq!(title["kind"], "artwork");
    assert_eq!(title["frames"], 3);

    let placed = send(json!({"op": "placeMedia", "source": source, "track": "V2", "frame": 1}))?;
    let row = &placed["placed"]["rows"][0];
    assert_eq!(row["track"], "V2");
    assert_eq!(row["start"], 1);
    assert_eq!(row["end"], 4);
    assert!(placed["placed"].get("creates").is_none());
    send(json!({"op": "save"}))?;
    assert_eq!(fs::read_to_string(root.join(source))?, artwork);
    assert!(
        fs::read_to_string(root.join("composition.timeline"))?
            .contains("[1,4) V2 \"art/Title #1.nothing\"")
    );
    Ok(())
}

#[test]
#[cfg(all(target_os = "macos", feature = "host-audio"))]
fn media_listing_skips_only_the_root_project_cover() -> Result<()> {
    use nothing_engine::editor::{EditorCommand, EditorSession};
    use serde_json::{Value, json};

    let project = tempfile::tempdir()?;
    let root = project.path();
    fs::create_dir(root.join("art"))?;
    fs::write(
        root.join("composition.timeline"),
        "composition fps 24/1 size 40x32\n[0,5) V1 artwork.nothing\n",
    )?;
    for source in [
        "artwork.nothing",
        "thumbnail.nothing",
        "art/thumbnail.nothing",
    ] {
        fs::write(root.join(source), "<scene width='40' height='32'/>")?;
    }

    let mut editor = EditorSession::open(root)?;
    let mut send = |mut request: Value| -> Result<Value> {
        request["revision"] = editor.state().revision.into();
        let command: EditorCommand = serde_json::from_value(request)?;
        Ok(editor.dispatch(command)?)
    };
    let listed = send(json!({"op": "listMedia"}))?;
    let sources: Vec<_> = listed["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["source"].as_str().unwrap())
        .collect();
    assert_eq!(sources, ["art/thumbnail.nothing", "artwork.nothing"]);

    let placed = send(json!({
        "op": "placeMedia", "source": "thumbnail.nothing", "track": "V2", "frame": 1, "length": 1
    }))?;
    assert_eq!(placed["placed"]["rows"][0]["track"], "V2");
    send(json!({"op": "save"}))?;
    assert!(
        fs::read_to_string(root.join("composition.timeline"))?
            .contains("[1,2) V2 thumbnail.nothing")
    );
    Ok(())
}

/// Whoever reads a named pipe waits until somebody writes into it, and nobody may ever do that.
#[test]
#[cfg(all(target_os = "macos", feature = "host-audio"))]
fn the_media_library_never_reads_a_named_pipe() -> Result<()> {
    use nothing_engine::editor::{EditorCommand, EditorSession};
    use serde_json::{Value, json};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    let (project, outside) = (tempfile::tempdir()?, tempfile::tempdir()?);
    let root = project.path();
    fs::write(
        root.join("composition.timeline"),
        "composition fps 24/1 size 40x32\n[0,5) V1 art.nothing\n",
    )?;
    fs::write(root.join("art.nothing"), "<scene/>")?;
    std::os::unix::fs::symlink("art.nothing", root.join("same.nothing"))?;
    for folder in ["act", "assets"] {
        fs::create_dir(root.join(folder))?;
    }
    let readers = Arc::new(AtomicUsize::new(0));
    for pipe in [
        "a.png",
        "b.gif",
        "c.mp4",
        "d.wav",
        "e.nothing",
        "act/composition.timeline",
        "assets/f.png",
    ] {
        let (pipe, readers) = (root.join(pipe), Arc::clone(&readers));
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&pipe)
                .status()?
                .success()
        );
        // Whoever writes into a pipe waits as well, until somebody reads it.
        std::thread::spawn(move || {
            while let Ok(_writer) = fs::OpenOptions::new().write(true).open(&pipe) {
                readers.fetch_add(1, Ordering::SeqCst);
            }
        });
    }

    let mut editor = EditorSession::open(root)?;
    let mut send = |mut request: Value| -> Result<Value> {
        request["revision"] = editor.state().revision.into();
        let command: EditorCommand = serde_json::from_value(request)?;
        Ok(editor.dispatch(command)?)
    };
    let listed = send(json!({"op": "listMedia"}))?;
    let sources: Vec<_> = listed["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["source"].as_str().unwrap())
        .collect();
    assert_eq!(sources, ["art.nothing", "same.nothing"]);
    assert_eq!(readers.load(Ordering::SeqCst), 0);
    for source in ["a.png", "e.nothing", "act"] {
        let place = json!({"op": "placeMedia", "source": source, "track": "V2", "frame": 0});
        assert!(send(place).is_err(), "{source}");
    }
    let empty = outside.path().join("f.png");
    fs::write(&empty, "")?;
    let imported = send(json!({"op": "importMedia", "files": [empty]}))?;
    assert_eq!(imported["sources"], json!(["assets/f-2.png"]));
    assert_eq!(readers.load(Ordering::SeqCst), 0);
    Ok(())
}

#[cfg(all(target_os = "macos", feature = "host-audio"))]
#[test]
fn a_movie_drop_preserves_the_last_sample_when_its_duration_ends_between_frames() -> Result<()> {
    use nothing_engine::editor::{EditorSession, Saving};
    use serde_json::{Value, json};
    use std::process::Command;

    let folder = tempfile::tempdir()?;
    let root = folder.path();
    fs::write(
        root.join("composition.timeline"),
        "composition fps 24/1 size 32x24\n[0,8) V1 base.nothing\n",
    )?;
    fs::write(
        root.join("base.nothing"),
        r##"<scene background="#000000FF"/>"##,
    )?;
    let write_clip = |name: &str, rate: u32, frames: u32| -> Result<()> {
        let status = Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-f", "lavfi", "-i"])
            .arg(format!("color=red:size=32x24:rate={rate}"))
            .arg("-frames:v")
            .arg(frames.to_string())
            .args(["-c:v", "ffv1", "-pix_fmt", "bgr0"])
            .arg(root.join(name))
            .status()?;
        anyhow::ensure!(status.success(), "ffmpeg could not generate {name}");
        Ok(())
    };
    write_clip("plate.mkv", 25, 3)?;
    write_clip("rounded.mkv", 240, 40)?;

    let mut editor = EditorSession::open_saving(root, Saving::Manual)?;
    let mut send = |mut request: Value| -> Result<Value> {
        request["revision"] = editor.state().revision.into();
        Ok(editor.dispatch(serde_json::from_value(request)?)?)
    };
    // The three source frames last 3/25 s. The third project frame starts
    // inside that interval, and its end at 1/8 s is outside it.
    let drop = |op| json!({"op": op, "source": "plate.mkv", "track": "V2", "frame": 1});
    let landing = send(drop("landMedia"))?;
    let placed = send(drop("placeMedia"))?;
    assert_eq!(placed["placed"]["rows"], landing["rows"]);
    assert_eq!(placed["placed"]["rows"][0]["end"], 4);
    let trimmed = send(json!({
        "op": "placeMedia", "source": "plate.mkv", "track": "V2", "frame": 5, "length": 2
    }))?;
    assert_eq!(trimmed["placed"]["rows"][0]["end"], 7);
    // The Matroska timestamps put the end at 167 ms, just past four frames
    // at 24 fps. The verified source grid still supplies four frames.
    let direct = send(json!({
        "op": "landMedia", "source": "rounded.mkv", "track": "V1", "frame": 8
    }))?;
    assert_eq!(direct["rows"][0]["end"], 12);
    let overlay = send(json!({
        "op": "placeMedia", "source": "rounded.mkv", "track": "V2", "frame": 8
    }))?;
    assert_eq!(overlay["placed"]["rows"][0]["end"], 12);
    send(json!({"op": "save"}))?;
    assert!(fs::read_to_string(root.join("plate.nothing"))?.contains(r#"dur="3/25s""#));
    assert!(fs::read_to_string(root.join("plate-2.nothing"))?.contains(r#"dur="2f""#));
    assert!(fs::read_to_string(root.join("rounded.nothing"))?.contains(r#"dur="4f""#));

    let mut engine = Engine::new(Project::load(root)?)?;
    let offset = (12 * 32 + 16) * 4;
    let last = engine.render(3)?;
    assert!(
        last.rgba[offset] > 200,
        "the last sample shows the red clip"
    );
    let after = engine.render(4)?;
    assert_eq!(&after.rgba[offset..offset + 4], &[0, 0, 0, 255]);
    Ok(())
}

#[cfg(feature = "host-audio")]
#[test]
fn opening_reports_the_first_missing_direct_media_row_with_its_composition_context() -> Result<()> {
    use anyhow::Context;
    use nothing_engine::{
        editor::{EditorOpening, EditorSession, OpeningCancellation},
        render_policy::RenderPolicy,
        render_runtime::RenderSize,
    };

    let folder = tempfile::tempdir()?;
    let root = folder.path().canonicalize()?;
    let index = root.join("composition.timeline");
    let child = root.join("child/composition.timeline");
    let header = "composition fps 24/1 size 32x24\n";
    fs::create_dir(root.join("child"))?;
    fs::write(root.join("base.nothing"), "<scene/>")?;
    fs::write(&child, format!("{header}[0,2) V1 child-missing.mp4\n"))?;

    for (rows, location, file) in [
        (
            "[1,2) A1 root-missing.wav\n[2,4) V1 child\n",
            format!("read composition {}: line 3", index.display()),
            root.join("root-missing.wav"),
        ),
        (
            "[1,3) V1 child\n[3,4) A1 root-missing.wav\n",
            format!(
                "read composition {}: line 3: read composition {}: line 2",
                index.display(),
                child.display(),
            ),
            root.join("child/child-missing.mp4"),
        ),
    ] {
        fs::write(&index, format!("{header}[0,1) V1 base.nothing\n{rows}"))?;
        let ordinary = EditorSession::open(&root)
            .err()
            .context("opened a project with a missing source")?;
        let early = EditorOpening::prepare(
            &root,
            RenderPolicy::BestEffort,
            0,
            RenderSize::Native,
            &OpeningCancellation::default(),
            |_| panic!("published an opening picture before validating source paths"),
        )
        .err()
        .context("opened a project with a missing source")?;
        let early = format!("{early:#}");
        assert_eq!(early, format!("{ordinary:#}"));
        assert!(
            early.contains(&format!("{location}: no media file at {}", file.display())),
            "{early}"
        );
    }
    Ok(())
}

#[cfg(all(target_os = "macos", feature = "host-audio"))]
#[test]
fn a_keyed_scene_preview_uses_its_inspected_extent_on_the_film_clock() -> Result<()> {
    use nothing_engine::editor::EditorSession;
    use serde_json::json;

    let folder = tempfile::tempdir()?;
    let root = folder.path();
    fs::write(
        root.join("composition.timeline"),
        "composition fps 30/1 size 40x24\n[0,30) V1 card.nothing in 6\n",
    )?;
    fs::write(
        root.join("card.nothing"),
        r##"<scene width="40" height="24" frame-rate="24">
          <shape translate-x="2" translate-y="8">
            <rect anchor-u="0" anchor-v="0" width="6" height="6"/>
            <fill><paint><solid color="#FF0000FF"/></paint></fill>
            <animate attributeName="translate-x" fill="freeze">
              <key frame="0" value="2" ease="linear"/>
              <key frame="240" value="32"/>
            </animate>
          </shape>
        </scene>"##,
    )?;

    let mut editor = EditorSession::open(root)?;
    let revision = editor.state().revision;
    let extent = editor.inspection().definitions["card.nothing"].source_duration;
    assert_eq!(extent, Some(301));

    // The frame grid is 30 fps even though the animation was authored at 24 fps.
    for (frame, x) in [(300, 34), (240, 28), (0, 4)] {
        let picture = editor.media_picture("card.nothing", frame, 40)?.unwrap();
        assert_eq!(Some(picture.frames), extent);
        assert_eq!(picture.frame, frame);
        assert_eq!(picture.size, [40, 24]);
        let pixel = 4 * (40 * 10 + x);
        assert_eq!(&picture.rgba[pixel..pixel + 4], &[255, 0, 0, 255]);
    }
    assert_eq!(editor.state().revision, revision);
    assert_eq!(editor.inspection().duration, 30);

    let listed = editor.dispatch(serde_json::from_value(json!({
        "op": "listMedia", "revision": revision,
    }))?)?;
    assert_eq!(listed["items"][0]["source"], "card.nothing");
    assert!(listed["items"][0].get("frames").is_none());
    let landing = editor.dispatch(serde_json::from_value(json!({
        "op": "landMedia", "revision": revision, "source": "card.nothing",
        "track": "V1", "frame": 30,
    }))?)?;
    assert_eq!(landing["rows"][0]["start"], 30);
    assert_eq!(landing["rows"][0]["end"], 180);
    Ok(())
}

#[cfg(all(target_os = "macos", feature = "host-audio"))]
#[test]
fn a_movie_preview_reuses_one_picture_index_and_ignores_embedded_audio() -> Result<()> {
    use nothing_engine::editor::EditorSession;
    use serde_json::json;
    use std::{env, os::unix::fs::PermissionsExt, path::Path, process::Command};

    const ROOT: &str = "NOTHING_MEDIA_PREVIEW_TEST_ROOT";
    const ORIGINAL_PATH: &str = "NOTHING_MEDIA_PREVIEW_TEST_ORIGINAL_PATH";
    const TEST: &str = "a_movie_preview_reuses_one_picture_index_and_ignores_embedded_audio";
    const COLORS: [[u8; 3]; 3] = [[255, 0, 0], [0, 255, 0], [0, 0, 255]];

    if let Some(root) = env::var_os(ROOT) {
        let root = Path::new(&root);
        let mut editor = EditorSession::open(root)?;
        let assert_picture =
            |editor: &mut EditorSession, frame, width, sample, [r, g, b]: [u8; 3]| -> Result<()> {
                let picture = editor.media_picture("colors.mkv", frame, width)?.unwrap();
                assert_eq!(picture.frame, sample);
                assert_eq!(picture.frames, 3);
                assert_eq!(picture.size, [width, 3 * width / 4]);
                let [w, h] = picture.size.map(|n| n as usize);
                let center = 4 * (w * (h / 2) + w / 2);
                assert_eq!(&picture.rgba[center..center + 4], &[r, g, b, 255]);
                Ok(())
            };
        let assert_work = |index_passes, audio_decodes| -> Result<()> {
            let commands = fs::read_to_string(root.join("commands"))?;
            assert_eq!(
                commands
                    .lines()
                    .filter(|line| line.starts_with("ffprobe ") && line.contains(" -show_frames "))
                    .count(),
                index_passes,
                "video indexing passes\n{commands}"
            );
            assert_eq!(
                commands
                    .lines()
                    .filter(|line| line.starts_with("ffmpeg ") && line.contains(" -map 0:a:0 "))
                    .count(),
                audio_decodes,
                "soundtrack decodes\n{commands}"
            );
            Ok(())
        };
        assert_picture(&mut editor, 0, 32, 0, COLORS[0])?;
        assert_picture(&mut editor, 1, 16, 1, COLORS[1])?;
        // The picture ends at 3/25 seconds, partway through the third 24 fps frame.
        assert_picture(&mut editor, u32::MAX, 16, 2, COLORS[2])?;
        assert_work(1, 0)?;

        let revision = editor.state().revision;
        editor.dispatch(serde_json::from_value(json!({
            "op": "addMarker", "revision": revision, "scope": "root",
            "span": {"kind": "point", "at": {"kind": "frames", "frame": 2}},
        }))?)?;
        assert_ne!(editor.state().revision, revision);
        assert_picture(&mut editor, 1, 32, 1, COLORS[1])?;
        assert_work(1, 0)?;

        fs::rename(root.join("reversed.mkv"), root.join("colors.mkv"))?;
        assert_picture(&mut editor, 0, 32, 0, COLORS[2])?;
        assert_work(2, 0)?;

        // Placement still measures the soundtrack. It covers two whole frames.
        let landing = editor.dispatch(serde_json::from_value(json!({
            "op": "landMedia", "source": "colors.mkv", "track": "V1", "frame": 8,
            "revision": editor.state().revision,
        }))?)?;
        let rows = landing["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        for (row, (track, end)) in rows.iter().zip([("V1", 11), ("A1", 10)]) {
            assert_eq!(row["track"], track);
            assert_eq!(row["start"], 8);
            assert_eq!(row["end"], end);
        }
        assert_work(2, 1)?;

        // The artwork preview uses footage already validated by the accepted film.
        drop(editor);
        fs::write(
            root.join("composition.timeline"),
            "composition fps 24/1 size 32x24\n[0,3) V1 card.nothing\n",
        )?;
        fs::write(
            root.join("card.nothing"),
            r#"<scene width="32" height="24" frame-rate="24">
                <sequence href="colors.mkv" begin="0f" dur="3/25s" source-start="0s" gain="0"/>
            </scene>"#,
        )?;
        let mut editor = EditorSession::open(root)?;
        assert_work(3, 1)?;
        let assert_poster = |editor: &mut EditorSession, width, color: [u8; 3]| -> Result<()> {
            let poster = editor.media_picture("card.nothing", 0, width)?.unwrap();
            assert_eq!((poster.frame, poster.frames), (0, 3));
            assert_eq!(poster.size, [width, 3 * width / 4]);
            let [w, h] = poster.size.map(|n| n as usize);
            let center = 4 * (w * (h / 2) + w / 2);
            assert_eq!(
                &poster.rgba[center..center + 4],
                &[color[0], color[1], color[2], 255]
            );
            assert!(poster.diagnostics.is_empty());
            Ok(())
        };
        assert_poster(&mut editor, 32, COLORS[2])?;
        assert_poster(&mut editor, 16, COLORS[2])?;
        assert_work(3, 1)?;

        // Select another tile before each replacement so the next poster is
        // prepared against the still-accepted index for the original file.
        editor.media_picture("base.nothing", 0, 16)?;
        fs::rename(root.join("poster-replacement.mkv"), root.join("colors.mkv"))?;
        assert_poster(&mut editor, 16, COLORS[0])?;
        assert_work(4, 1)?;

        editor.media_picture("base.nothing", 0, 16)?;
        fs::rename(root.join("short.mkv"), root.join("colors.mkv"))?;
        let Err(error) = editor.media_picture("card.nothing", 0, 16) else {
            anyhow::bail!("a shorter replacement must fail the original interval");
        };
        assert!(error.to_string().contains("source interval"), "{error}");
        assert_work(5, 1)?;
        return Ok(());
    }

    let folder = tempfile::tempdir()?;
    let root = folder.path();
    fs::write(
        root.join("composition.timeline"),
        "composition fps 24/1 size 32x24\n[0,8) V1 base.nothing\n",
    )?;
    fs::write(
        root.join("base.nothing"),
        r##"<scene background="#000000FF"/>"##,
    )?;
    // Synthetic CC0 media. Each solid color identifies a source frame independently.
    for (frame, color) in COLORS.into_iter().enumerate() {
        let mut ppm = b"P6\n32 24\n255\n".to_vec();
        ppm.extend(color.repeat(32 * 24));
        fs::write(root.join(format!("frame{frame}.ppm")), ppm)?;
    }
    for (filter, movie) in [
        ("null", "colors.mkv"),
        ("reverse", "reversed.mkv"),
        ("trim=end_frame=1", "short.mkv"),
    ] {
        let generated = Command::new("ffmpeg")
            .current_dir(root)
            .args([
                "-nostdin",
                "-v",
                "error",
                "-framerate",
                "25",
                "-i",
                "frame%d.ppm",
            ])
            .args(["-f", "lavfi", "-i", "sine=frequency=440:duration=0.12"])
            .args([
                "-vf",
                filter,
                "-c:v",
                "ffv1",
                "-pix_fmt",
                "bgr0",
                "-c:a",
                "pcm_s16le",
                movie,
            ])
            .output()?;
        anyhow::ensure!(
            generated.status.success(),
            "generate A/V fixture {movie}: {}",
            String::from_utf8_lossy(&generated.stderr)
        );
    }
    fs::copy(root.join("colors.mkv"), root.join("poster-replacement.mkv"))?;

    // Keep the tracing PATH local to this invocation of the test binary.
    let bin = root.join("bin");
    fs::create_dir(&bin)?;
    for tool in ["ffprobe", "ffmpeg"] {
        let script = bin.join(tool);
        fs::write(
            &script,
            r#"#!/bin/sh
tool=${0##*/}
printf '%s %s\n' "$tool" "$*" >> "$NOTHING_MEDIA_PREVIEW_TEST_ROOT/commands"
PATH="$NOTHING_MEDIA_PREVIEW_TEST_ORIGINAL_PATH"
export PATH
exec "$tool" "$@"
"#,
        )?;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755))?;
    }
    let original_path = env::var_os("PATH").unwrap_or_default();
    let path = env::join_paths(std::iter::once(bin).chain(env::split_paths(&original_path)))?;
    let child = Command::new(env::current_exe()?)
        .args(["--exact", TEST, "--nocapture"])
        .env(ROOT, root)
        .env(ORIGINAL_PATH, original_path)
        .env("PATH", path)
        .output()?;
    anyhow::ensure!(
        child.status.success(),
        "preview requests failed: {}\n{}",
        String::from_utf8_lossy(&child.stdout),
        String::from_utf8_lossy(&child.stderr)
    );
    Ok(())
}

#[cfg(all(target_os = "macos", feature = "host-audio"))]
#[test]
fn an_image_drop_rotates_about_its_center_and_removing_its_drawable_keeps_the_row() -> Result<()> {
    use nothing_engine::editor::EditorSession;
    use serde_json::{Value, json};

    let folder = tempfile::tempdir()?;
    let root = folder.path();
    let index = root.join("composition.timeline");
    fs::write(
        &index,
        "composition fps 24/1 size 80x64\n[0,8) V1 base.nothing\n",
    )?;
    fs::write(
        root.join("base.nothing"),
        r##"<scene background="#FFFFFFFF"/>"##,
    )?;
    let mut png = png::Encoder::new(fs::File::create(root.join("mark.png"))?, 24, 14);
    png.set_color(png::ColorType::Rgba);
    let mut writer = png.write_header()?;
    writer.write_image_data(&[255, 0, 0, 255].repeat(24 * 14))?;
    writer.finish()?;

    let mut editor = EditorSession::open(root)?;
    let mut send = |mut request: Value| -> Result<Value> {
        request["revision"] = editor.state().revision.into();
        Ok(editor.dispatch(serde_json::from_value(request)?)?)
    };
    let landed = send(
        json!({"op": "placeMedia", "source": "mark.png", "point": [27.99,24], "frame": 0, "length": 4}),
    )?;
    assert_eq!(landed["placed"]["creates"], "mark.nothing");
    let scene = root.join("mark.nothing");
    let source = fs::read_to_string(&scene)?;
    assert!(source.contains(r#"<image href="mark.png"/>"#));
    assert!(source.contains(r#"<shape translate-x="27.99" translate-y="24">"#));
    let render = || Ok::<_, anyhow::Error>(Engine::new(Project::load(root)?)?.render(0)?.rgba);
    let pixel = |rgba: &[u8], [x, y]: [usize; 2]| -> [u8; 4] {
        rgba[(80 * y + x) * 4..][..4].try_into().unwrap()
    };
    let red = [255, 0, 0, 255];
    let white = [255; 4];
    let before = render()?;
    assert_eq!(pixel(&before, [38, 24]), red);
    assert_eq!(pixel(&before, [28, 33]), white);

    let held = send(json!({"op": "beginTransform", "frame": 0, "point": [50,7]}))?;
    assert_eq!(held["transform"]["kind"], "rotate", "{held}");
    let pivot = &held["transform"]["center"];
    assert!((pivot[0].as_f64().unwrap() - 27.99).abs() < 1e-4);
    assert_eq!(pivot[1], 24.0);
    send(json!({"op": "updateTransform", "point": [45,46]}))?;
    send(json!({"op": "finishTransform"}))?;
    let rotated = render()?;
    assert_eq!(pixel(&rotated, [28, 24]), red);
    assert_eq!(pixel(&rotated, [38, 24]), white);
    assert_eq!(pixel(&rotated, [28, 33]), red);
    send(json!({"op":"undo"}))?;
    assert_eq!(fs::read_to_string(&scene)?, source);

    let rows = fs::read(&index)?;
    let occurrence = landed["placed"]["rows"][0]["occurrence"].as_str().unwrap();
    send(
        json!({"op":"remove", "targets":[{"kind":"layer", "occurrence":occurrence, "layers":[0]}]}),
    )?;
    assert_eq!(fs::read(&index)?, rows);
    assert!(!fs::read_to_string(&scene)?.contains("<shape"));
    send(json!({"op":"undo"}))?;
    assert_eq!(fs::read_to_string(&scene)?, source);
    Ok(())
}

/// A file that a drop brings in belongs to the film like the ones it was opened with.
#[cfg(all(target_os = "macos", feature = "host-audio"))]
mod dropped_files {
    use super::*;
    use nothing_engine::editor::{EditorError, EditorSession, Saving};
    use serde_json::{Value, json};

    /// A film of two scenes. Beside it lie a scene, a composition and a picture
    /// that it doesn't use yet.
    fn film() -> Result<tempfile::TempDir> {
        let folder = tempfile::tempdir()?;
        let root = folder.path();
        fs::create_dir(root.join("inner"))?;
        for scene in ["base", "loose", "second", "inner/deep"] {
            fs::write(
                root.join(scene).with_extension("nothing"),
                r##"<scene><shape translate-x="1" translate-y="16"><rect width="8" height="8"/><fill><paint><solid color="#FF0000FF"/></paint></fill></shape></scene>"##,
            )?;
        }
        fs::write(
            root.join("composition.timeline"),
            "composition fps 24/1 size 40x32\n[0,8) V1 base.nothing\n[0,8) V2 second.nothing\n",
        )?;
        fs::write(
            root.join("inner/composition.timeline"),
            "composition fps 24/1 size 40x32\nmarker 7 at 3f \"Here\"\n[0,8) V1 deep.nothing\n[0,4) V2 deep.nothing\n",
        )?;
        let mut png = png::Encoder::new(fs::File::create(root.join("mark.png"))?, 4, 4);
        png.set_color(png::ColorType::Rgba);
        png.write_header()?.write_image_data(&[255; 4 * 4 * 4])?;
        Ok(folder)
    }

    fn send(editor: &mut EditorSession, mut request: Value) -> Result<Value, EditorError> {
        request["revision"] = editor.state().revision.into();
        editor.dispatch(serde_json::from_value(request).unwrap())
    }

    fn place(source: &str) -> Value {
        json!({"op": "placeMedia", "source": source, "track": "V3", "frame": 0})
    }

    /// Move the box of a scene to the x of 5.
    fn shift(occurrence: &str) -> Value {
        json!({
            "op": "setProperty", "property": "translate-x", "value": 5, "frame": 0,
            "layer": {"occurrence": occurrence, "layers": [0]},
        })
    }

    #[test]
    fn a_scene_is_edited_and_saved() -> Result<()> {
        let folder = film()?;
        let text = |file: &str| fs::read_to_string(folder.path().join(file));
        let shifted = || {
            ["loose.nothing", "second.nothing"]
                .map(|file| text(file).unwrap().contains(r#"translate-x="5""#))
        };
        let mut editor = EditorSession::open(folder.path())?;
        let mut send = |request| -> Result<()> {
            send(&mut editor, request)?;
            let state = editor.state();
            assert!(!state.dirty && state.unsaved.is_none(), "{state:?}");
            Ok(())
        };
        let film = text("composition.timeline")?;
        send(place("loose.nothing"))?;
        send(shift("V3:loose.nothing@0"))?;
        assert_eq!(shifted(), [true, false]);
        send(shift("V2:second.nothing@0"))?;
        assert_eq!(shifted(), [true, true]);

        let edited = text("composition.timeline")?;
        for expected in [[true, false], [false, false], [false, false]] {
            send(json!({"op": "undo"}))?;
            assert_eq!(shifted(), expected);
        }
        assert_eq!(text("composition.timeline")?, film);
        for expected in [[false, false], [true, false], [true, true]] {
            send(json!({"op": "redo"}))?;
            assert_eq!(shifted(), expected);
        }
        assert_eq!(text("composition.timeline")?, edited);
        Ok(())
    }

    #[test]
    fn a_composition_is_edited_and_saved() -> Result<()> {
        let folder = film()?;
        let texts = || {
            ["composition.timeline", "deep.nothing"]
                .map(|file| fs::read_to_string(folder.path().join("inner").join(file)).unwrap())
        };
        let mut editor = EditorSession::open(folder.path())?;
        let before = texts();
        let landed = send(&mut editor, place("inner"))?;
        let inner = landed["placed"]["rows"][0]["occurrence"].as_str().unwrap();
        let mut send = |request| -> Result<()> {
            send(&mut editor, request)?;
            let state = editor.state();
            assert!(!state.dirty && state.unsaved.is_none(), "{state:?}");
            Ok(())
        };
        send(json!({
            "op": "setMarker", "file": "inner/composition.timeline", "markerId": "7",
            "span": {"kind": "point", "at": {"kind": "frames", "frame": 3}}, "label": "There",
        }))?;
        send(json!({"op": "renameTimeline", "scope": inner, "name": "Inner"}))?;
        send(json!({
            "op": "remove",
            "targets": [{"kind": "placement", "occurrence": format!("{inner}/V2:deep.nothing@0")}],
        }))?;
        send(shift(&format!("{inner}/V1:deep.nothing@0")))?;
        let [index, scene] = texts();
        assert!(index.contains("There") && index.contains("Inner") && !index.contains("V2"));
        assert!(scene.contains(r#"translate-x="5""#));
        for _ in 0..4 {
            send(json!({"op": "undo"}))?;
        }
        assert_eq!(texts(), before);
        Ok(())
    }

    #[test]
    fn a_session_that_keeps_a_draft_writes_a_scene_and_takes_it_back() -> Result<()> {
        let folder = film()?;
        let texts = || {
            ["composition.timeline", "loose.nothing"]
                .map(|file| fs::read_to_string(folder.path().join(file)).unwrap())
        };
        let mut editor = EditorSession::open_saving(folder.path(), Saving::Manual)?;
        // Tells whether something is left to save.
        let mut send = |request| -> Result<bool> {
            send(&mut editor, request)?;
            Ok(editor.state().dirty)
        };
        let before = texts();
        assert!(send(place("loose.nothing"))?);
        assert!(!send(json!({"op": "undo"}))?);

        assert!(send(place("loose.nothing"))?);
        assert!(send(shift("V3:loose.nothing@0"))?);
        assert_eq!(texts(), before);
        assert!(!send(json!({"op": "save"}))?);
        assert!(texts()[1].contains(r#"translate-x="5""#));

        // Both steps back at once: the film no longer has the scene, and the
        // scene has its text again.
        assert!(send(json!({"op": "undo"}))?);
        assert!(send(json!({"op": "undo"}))?);
        assert!(!send(json!({"op": "save"}))?);
        assert_eq!(texts(), before);
        Ok(())
    }

    #[test]
    fn a_draft_is_saved_whole_though_a_new_scene_has_left_the_film() -> Result<()> {
        let folder = film()?;
        let text = |file: &str| fs::read_to_string(folder.path().join(file));
        let mut editor = EditorSession::open_saving(folder.path(), Saving::Manual)?;
        send(&mut editor, shift("V2:second.nothing@0"))?;
        // A composition gets a scene for the picture. Then it leaves the film.
        let landed = send(&mut editor, place("inner"))?;
        let inner = &landed["placed"]["rows"][0]["occurrence"];
        let mut picture = place("mark.png");
        picture["scope"] = inner.clone();
        send(&mut editor, picture)?;
        send(
            &mut editor,
            json!({"op": "remove", "targets": [{"kind": "placement", "occurrence": inner}]}),
        )?;
        send(&mut editor, json!({"op": "save"}))?;
        assert!(!editor.state().dirty);
        assert!(text("inner/composition.timeline")?.contains("mark.nothing"));
        assert!(text("inner/mark.nothing")?.contains("mark.png"));
        assert!(text("second.nothing")?.contains(r#"translate-x="5""#));
        Ok(())
    }

    #[test]
    fn a_drop_never_writes_over_what_somebody_else_wrote() -> Result<()> {
        let folder = film()?;
        let [loose, mark] = ["loose.nothing", "mark.nothing"].map(|file| folder.path().join(file));
        let theirs = fs::read_to_string(&loose)?.replace(r#"width="8""#, r#"width="9""#);

        // The dropped scene itself, and the place of a scene that the drop of
        // a picture made up.
        for (source, file, code) in [
            ("loose.nothing", &loose, "diskConflict"),
            ("mark.png", &mark, "operationFailed"),
        ] {
            let mut editor = EditorSession::open_saving(folder.path(), Saving::Manual)?;
            send(&mut editor, place(source))?;
            fs::write(file, &theirs)?;
            let refused = send(&mut editor, json!({"op": "save"})).unwrap_err();
            assert_eq!(refused.code, code, "{refused}");
            assert_eq!(fs::read_to_string(file)?, theirs);
        }

        // Taken back, changed by somebody else and dropped again, it comes in
        // as they left it.
        let mut editor = EditorSession::open(folder.path())?;
        send(&mut editor, place("loose.nothing"))?;
        send(&mut editor, json!({"op": "undo"}))?;
        let theirs = theirs.replace(r#"height="8""#, r#"height="7""#);
        fs::write(&loose, &theirs)?;
        let refused = send(&mut editor, place("loose.nothing")).unwrap_err();
        assert_eq!(refused.code, "outsideChange", "{refused}");
        send(&mut editor, json!({"op": "reload"}))?;
        send(&mut editor, place("loose.nothing"))?;
        assert_eq!(fs::read_to_string(&loose)?, theirs);
        send(&mut editor, shift("V3:loose.nothing@0"))?;
        assert_eq!(
            fs::read_to_string(&loose)?,
            theirs.replace(r#"translate-x="1""#, r#"translate-x="5""#)
        );
        Ok(())
    }
}
