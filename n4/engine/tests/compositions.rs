#![cfg(all(feature = "host-audio", unix))]
//! A film is a tree of composition folders (RFC 0011).

use anyhow::{Result, ensure};
use n4_engine::AuthoringDocument;
use n4_engine::editor::{Edge, EditorCommand, EditorSession};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::{Duration, Instant},
};
use tempfile::TempDir;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// A scratch copy of Signal Atlas, which a test may edit and save.
fn atlas() -> Result<TempDir> {
    fn copy(from: &Path, to: &Path) -> Result<()> {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let (path, name) = entry.map(|entry| (entry.path(), entry.file_name()))?;
            if path.is_dir() {
                copy(&path, &to.join(name))?;
            } else {
                fs::copy(&path, to.join(name))?;
            }
        }
        Ok(())
    }
    let dir = tempfile::tempdir()?;
    copy(
        &repo().join("examples/signal-atlas"),
        &dir.path().join("film"),
    )?;
    Ok(dir)
}

fn frames(project: &Path, range: std::ops::Range<u32>) -> Result<Vec<Arc<Vec<u8>>>> {
    let mut session = EditorSession::open(project)?;
    range
        .map(|frame| Ok(session.render(0, frame)?.rgba))
        .collect()
}

/// Placements as an editor sees them, without the files their definitions come from.
fn placements(project: &Path) -> Result<Value> {
    let inspection = serde_json::to_value(AuthoringDocument::load(project, None)?.inspection()?)?;
    Ok(inspection["placements"].clone())
}

/// Films made before the composition layout are converted once by a script.
/// The reader no longer opens them, so the check is on what the script writes.
#[test]
fn the_converter_turns_a_master_and_its_indented_rows_into_folders() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let old = dir.path().join("old");
    fs::create_dir_all(old.join("sequences"))?;
    fs::create_dir_all(old.join("assets"))?;
    fs::write(
        // The one fixture in the older layout, as input for the converter.
        old.join("project.proj"),
        "project trial fps 24/1 size 64x36  # heading\n# the opening\n[0,10) V1 plate\n[2,8) V2 badge in 3\n[10,30) V1 act\n  # inside the act\n  [0,12) V1 plate\n  [12,20) V1 moving\n    [0,8) CAM wide\n",
    )?;
    let moving = r##"<sequence background="#102030" camera="wide"><camera id="wide"/></sequence>"##;
    for (name, text) in [("moving", moving), ("badge", SLIDER_ART)] {
        fs::write(old.join(format!("sequences/{name}.xml")), text)?;
    }
    // A detail shared with another film is a relative link, written from sequences/.
    fs::create_dir(dir.path().join("shared"))?;
    fs::write(
        dir.path().join("shared/plate.xml"),
        r##"<sequence background="#301010"/>"##,
    )?;
    std::os::unix::fs::symlink("../../shared/plate.xml", old.join("sequences/plate.xml"))?;
    fs::write(old.join("assets/note.txt"), "kept")?;
    let new = dir.path().join("new");
    let converter = repo().join("format/migrations/convert-to-compositions.py");
    let run = |to: &Path| -> Result<bool> {
        Ok(Command::new("python3")
            .arg(&converter)
            .args([&old, to])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()?
            .success())
    };
    // The engine says what to do with the older layout and does not read it.
    let unread = match AuthoringDocument::load(&old, None) {
        Ok(_) => panic!("the older layout no longer opens"),
        Err(error) => format!("{error:#}"),
    };
    assert!(unread.contains("convert-to-compositions.py"), "{unread}");
    assert!(run(&new)?);
    assert!(
        !run(&new)?,
        "the converter never writes into an existing folder"
    );
    assert_eq!(
        fs::read_to_string(new.join("composition.timeline"))?,
        "composition fps 24/1 size 64x36  # heading\n# the opening\n[0,10) V1 plate\n[2,8) V2 badge in 3\n[10,30) V1 act\n"
    );
    assert_eq!(
        fs::read_to_string(new.join("act/composition.timeline"))?,
        "composition fps 24/1 size 64x36\n# inside the act\n[0,12) V1 ../plate\n[12,20) V1 ../moving\n  [0,8) CAM wide\n"
    );
    assert_eq!(fs::read_to_string(new.join("assets/note.txt"))?, "kept");
    assert!(new.join("badge.xml").is_file() && !new.join("sequences").exists());
    // The link moved up a folder and still points at the shared file.
    assert_eq!(
        fs::read_link(new.join("plate.xml"))?,
        Path::new("../shared/plate.xml")
    );

    // The result is a film: the act is a composition with its own length.
    let inspection = AuthoringDocument::load(&new, None)?.inspection()?;
    assert_eq!(inspection.duration, 30);
    assert_eq!(inspection.definitions["act"].duration, Some(20));
    assert!(
        inspection
            .placement("V1:act@10/V1:moving@12/CAM:wide@0")
            .is_some()
    );
    assert_eq!(inspection.placement("V2:badge@2").unwrap().inpoint, 3);

    // Line endings stay as they were written.
    let master = old.join("project.proj");
    fs::write(&master, fs::read_to_string(&master)?.replace('\n', "\r\n"))?;
    let windows = dir.path().join("windows");
    assert!(run(&windows)?);
    for index in ["composition.timeline", "act/composition.timeline"] {
        let text = fs::read_to_string(windows.join(index))?;
        assert_eq!(text.matches('\n').count(), text.matches("\r\n").count());
        assert!(text.ends_with("\r\n"), "{index}");
    }
    AuthoringDocument::load(&windows, None)?;
    Ok(())
}

#[test]
fn the_filename_cutover_migrates_nested_indexes_without_rewriting_them() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    let child = root.join("act");
    fs::create_dir(&child)?;
    let root_index = format!("{HEADER}[0,2) V1 act\n");
    let child_index = format!("{HEADER}# Opening\n[0,2) V1 ../plate\n");
    fs::write(root.join("composition.n4"), &root_index)?;
    fs::write(child.join("composition.n4"), &child_index)?;
    fs::write(
        root.join("plate.xml"),
        r##"<sequence background="#000000"/>"##,
    )?;
    let diagnose = |path: &Path| {
        let error = AuthoringDocument::load(path, None)
            .err()
            .expect("legacy index opens");
        assert!(
            format!("{error:#}").contains("rename-timelines.py"),
            "{error:#}"
        );
    };
    diagnose(root);
    diagnose(&root.join("composition.n4"));

    let migrate = || -> Result<bool> {
        Ok(Command::new("python3")
            .arg(repo().join("format/migrations/rename-timelines.py"))
            .arg(root)
            .output()?
            .status
            .success())
    };
    let new_child_index = child.join("composition.timeline");
    fs::write(&new_child_index, "keep the existing file")?;
    assert!(!migrate()?);
    assert!(root.join("composition.n4").is_file());
    assert_eq!(
        fs::read_to_string(&new_child_index)?,
        "keep the existing file"
    );
    fs::remove_file(&new_child_index)?;

    let new_root_index = root.join("composition.timeline");
    fs::rename(root.join("composition.n4"), &new_root_index)?;
    diagnose(root);
    assert!(migrate()?);
    assert_eq!(fs::read_to_string(new_root_index)?, root_index);
    assert_eq!(fs::read_to_string(new_child_index)?, child_index);
    assert!(!child.join("composition.n4").exists());
    assert_eq!(
        AuthoringDocument::load(root, None)?.inspection()?.duration,
        2
    );
    Ok(())
}

const HEADER: &str = "composition fps 24/1 size 64x36\n";
const SLIDER_ART: &str =
    r##"<sequence><rect y="8" width="6" height="6" fill="#00ff00"/></sequence>"##;
const SLIDER: &str = r##"<rect y="8" width="6" height="6" fill="#00ff00">
  <animate attributeName="x"><key frame="0" value="0"/><key frame="20" value="50"/></animate>
</rect>"##;

/// A film that places the two-shot `act` twice: whole, then a window of its middle.
fn reuse(rows: &str) -> Result<TempDir> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fs::create_dir_all(root.join("act"))?;
    fs::create_dir_all(root.join("shared"))?;
    fs::write(root.join("composition.timeline"), format!("{HEADER}{rows}"))?;
    fs::write(
        root.join("act/composition.timeline"),
        format!(
            "{HEADER}[0,10) V1 opening\n[5,15) V2 ../shared/badge\n[10,30) V1 moving\n  [0,8) CAM wide\n  [8,20) CAM close\n"
        ),
    )?;
    fs::write(
        root.join("act/opening.xml"),
        r##"<sequence background="#301010"/>"##,
    )?;
    fs::write(
        root.join("act/moving.xml"),
        format!(
            r##"<sequence background="#102030" camera="wide"><camera id="wide"/><camera id="close" center-x="32" center-y="18" zoom="2"/>{SLIDER}</sequence>"##
        ),
    )?;
    fs::write(
        root.join("plate.xml"),
        r##"<sequence background="#000000"/>"##,
    )?;
    // The badge draws a mark that lies beside it, named from its own folder.
    fs::write(
        root.join("shared/badge.xml"),
        r#"<sequence><svg source="mark.svg" position="40 20"/></sequence>"#,
    )?;
    fs::write(
        root.join("shared/mark.svg"),
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="12" height="8"><path d="M0 0H12V8H0Z" fill="#ffcc00"/></svg>"##,
    )?;
    Ok(dir)
}

#[test]
fn a_composition_placed_twice_shows_a_window_of_the_same_edit() -> Result<()> {
    let film = reuse("[0,30) V1 act\n[30,45) V1 act in 10\n[45,50) V1 plate\n")?;
    let pictures = frames(film.path(), 0..50)?;
    // The second use shows frames 10 to 24 of the act: the tail of the badge, the
    // moving shot from its start, and the camera cut eight frames into that shot.
    assert_eq!(pictures[30..45], pictures[10..25]);
    assert_ne!(pictures[30], pictures[35], "the badge ends five frames in");
    assert_ne!(
        pictures[37], pictures[38],
        "the camera cuts at act frame 18"
    );
    assert_ne!(pictures[0], pictures[10]);

    let shown = placements(film.path())?;
    let second = &shown[1];
    assert_eq!(second["path"], "V1:act@30");
    assert_eq!(second["in"], 10);
    // Inside the second use only what its window shows has film frames.
    let inner: Vec<_> = second["children"]
        .as_array()
        .unwrap()
        .iter()
        .map(|child| {
            (
                child["path"].as_str().unwrap(),
                child["project"].clone(),
                child.get("in").cloned(),
            )
        })
        .collect();
    assert_eq!(
        inner,
        [
            ("V1:act@30/V2:badge@5", json!([30, 35]), Some(json!(5))),
            ("V1:act@30/V1:moving@10", json!([30, 45]), None),
        ]
    );
    // One definition serves both uses.
    let doc = AuthoringDocument::load(film.path(), None)?;
    let mut ids: Vec<_> = doc.detail_ids().collect();
    ids.sort_unstable();
    assert_eq!(ids, ["act/moving", "act/opening", "plate", "shared/badge"]);
    Ok(())
}

#[test]
fn what_cannot_be_placed_is_reported_with_its_path() -> Result<()> {
    let failure = |film: &TempDir| match AuthoringDocument::load(film.path(), None) {
        Ok(_) => panic!("the film should not load"),
        Err(error) => format!("{error:#}"),
    };
    let film = reuse("[0,40) V1 act\n")?;
    assert!(failure(&film).contains("shows frames 0 to 40 of a composition that is 30 long"));
    let film = reuse("[0,30) V1 act\n[0,10) V2 act\n")?;
    assert!(failure(&film).contains("a composition is placed on V1"));
    let film = reuse("[0,30) V1 act\n  [0,30) V1 plate\n")?;
    assert!(failure(&film).contains("by placing a composition folder"));
    let film = reuse("[0,30) V1 missing\n")?;
    let message = failure(&film);
    assert!(
        message.contains("nothing to place at") && message.contains("missing"),
        "{message}"
    );

    // Two compositions that place each other name both folders.
    let film = reuse("[0,30) V1 act\n")?;
    fs::write(
        film.path().join("act/composition.timeline"),
        format!("{HEADER}[0,30) V1 ..\n"),
    )?;
    let message = failure(&film);
    assert!(
        message.contains("a composition contains itself"),
        "{message}"
    );
    assert!(
        message.contains("act") && message.contains(" → "),
        "{message}"
    );

    let film = reuse("[0,30) V1 act\n")?;
    let index = film.path().join("act/composition.timeline");
    fs::write(
        &index,
        fs::read_to_string(&index)?.replace("fps 24/1", "fps 30/1"),
    )?;
    assert!(failure(&film).contains("must have the frame rate and size of the film"));
    Ok(())
}

#[test]
fn a_composition_opens_as_a_film_and_takes_the_row_edits() -> Result<()> {
    // The act alone is a film: any composition opens.
    let film = reuse("[0,30) V1 act\n[30,35) V1 plate\n")?;
    let alone = frames(&film.path().join("act"), 0..30)?;
    assert_eq!(alone, frames(film.path(), 0..30)?);

    let mut session = EditorSession::open(film.path())?;
    let moved = session.dispatch(EditorCommand::MovePlacement {
        revision: 0,
        occurrence: "V1:act@0".into(),
        start: None,
        index: Some(1),
        end: None,
        edge: None,
        track: None,
        mode: None,
    })?;
    assert_eq!(moved["state"]["revision"], 1);
    session.dispatch(EditorCommand::Save { revision: 1 })?;
    assert_eq!(
        fs::read_to_string(film.path().join("composition.timeline"))?,
        format!("{HEADER}[0,5) V1 plate\n[5,35) V1 act\n")
    );
    let reordered = frames(film.path(), 5..35)?;
    assert_eq!(reordered, alone);
    Ok(())
}

#[test]
fn a_composition_is_a_definition_and_a_use_lists_what_its_window_shows() -> Result<()> {
    let film = reuse("[0,30) V1 act\n[30,45) V1 act in 10\n[45,50) V1 plate\n")?;
    let inspection = AuthoringDocument::load(film.path(), None)?.inspection()?;
    let uses: Vec<_> = inspection.uses("act").iter().map(|p| &*p.path).collect();
    assert_eq!(uses, ["V1:act@0", "V1:act@30"]);

    // The definition lists every row on the act's own clock, with its camera cuts.
    let act = serde_json::to_value(&inspection.definitions["act"])?;
    assert_eq!(act["file"], "act/composition.timeline");
    assert_eq!(act["duration"], 30);
    let rows: Vec<_> = act["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["path"].as_str().unwrap(),
                row["local"].clone(),
                row["definition"].as_str().unwrap(),
                row["children"].as_array().map_or(0, Vec::len),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("V1:opening@0", json!([0, 10]), "act/opening", 0),
            ("V2:badge@5", json!([5, 15]), "shared/badge", 0),
            ("V1:moving@10", json!([10, 30]), "act/moving", 2),
        ]
    );
    // The second use hides the opening. It is still a row of the definition.
    let second = inspection.placement("V1:act@30").unwrap();
    assert!(second.children.iter().all(|child| child.name != "opening"));
    assert!(inspection.placement("V1:act@0/V1:opening@0").is_some());

    // A selected row names the index that states it, so an agent edits the right file.
    let mut session = EditorSession::open(film.path())?;
    let mut source = |occurrence: &str| -> Result<Value> {
        let picked = session.dispatch(EditorCommand::Select {
            revision: 0,
            target: Some(serde_json::from_value(
                json!({"kind": "placement", "occurrence": occurrence}),
            )?),
            targets: None,
        })?;
        Ok(picked["selectionSource"]["file"].clone())
    };
    assert_eq!(source("V1:act@30")?, "composition.timeline");
    assert_eq!(source("V1:act@30/V2:badge@5")?, "act/composition.timeline");
    assert_eq!(
        source("V1:act@0/V1:moving@10/CAM:close@8")?,
        "act/composition.timeline"
    );
    drop(session);

    // A window that cuts the head of a shot leaves its camera cut rows at the
    // addresses the index gives them, with the film frames this use shows.
    let late = reuse("[0,8) V1 act in 22\n[8,13) V1 plate\n")?;
    let document = AuthoringDocument::load(late.path(), None)?;
    let shown = serde_json::to_value(document.inspection()?)?;
    let moving = &shown["placements"][0]["children"][0];
    assert_eq!(moving["path"], "V1:act@0/V1:moving@10");
    assert_eq!(moving["children"].as_array().map(Vec::len), Some(1));
    let cut = &moving["children"][0];
    assert_eq!(cut["path"], "V1:act@0/V1:moving@10/CAM:close@8");
    assert_eq!(cut["local"], json!([8, 20]));
    assert_eq!(cut["project"], json!([0, 8]));
    // No use shows the opening or the badge there. They are still read and listed.
    let mut ids: Vec<_> = document.detail_ids().collect();
    ids.sort_unstable();
    assert_eq!(ids, ["act/moving", "act/opening", "plate", "shared/badge"]);
    fs::write(late.path().join("act/opening.xml"), "<sequence")?;
    let message = match AuthoringDocument::load(late.path(), None) {
        Ok(_) => panic!("a broken file in a hidden row is still broken"),
        Err(error) => format!("{error:#}"),
    };
    assert!(message.contains("opening.xml"), "{message}");
    // So is a use whose own window does not fit, inside a part no one shows.
    let nested = reuse("[0,8) V1 outer in 30\n[8,13) V1 plate\n")?;
    fs::create_dir(nested.path().join("outer"))?;
    fs::write(
        nested.path().join("outer/composition.timeline"),
        format!("{HEADER}[0,30) V1 ../act in 5\n[30,38) V1 ../plate\n"),
    )?;
    let message = match AuthoringDocument::load(nested.path(), None) {
        Ok(_) => panic!("the hidden use shows frames past the end of the act"),
        Err(error) => format!("{error:#}"),
    };
    assert!(
        message.contains("shows frames 5 to 35 of a composition that is 30 long"),
        "{message}"
    );

    // A window ends a shot early. The warning counts the frames this use shows.
    let cut = reuse("[0,15) V1 clip\n")?;
    fs::create_dir(cut.path().join("clip"))?;
    fs::write(
        cut.path().join("clip/composition.timeline"),
        format!("{HEADER}[0,20) V1 long\n"),
    )?;
    fs::write(
        cut.path().join("clip/long.json"),
        r#"{"background":{"color":[0,0,0]},"graphics":[{"span":[0,18],"content":{"type":"image","source":"a.png"}}]}"#,
    )?;
    assert_eq!(
        AuthoringDocument::load(cut.path(), None)?.cut_artwork()?,
        ["V1:clip@0/V1:long@0: layer 0 is timed to frame 18 and the placement ends at frame 15"]
    );

    // One name is one thing.
    fs::write(
        film.path().join("act.xml"),
        r##"<sequence background="#000000"/>"##,
    )?;
    let message = match AuthoringDocument::load(film.path(), None) {
        Ok(_) => panic!("two things share the name act"),
        Err(error) => format!("{error:#}"),
    };
    assert!(message.contains("names both the composition"), "{message}");
    Ok(())
}

/// Rewrite one file under the film, reload the open session, and return the change report.
fn reload(session: &mut EditorSession, file: &Path, from: &str, to: &str) -> Result<Value> {
    let text = fs::read_to_string(file)?;
    ensure!(text.contains(from), "{from:?} is not in {}", file.display());
    fs::write(file, text.replace(from, to))?;
    let revision = session.state().revision;
    Ok(session.dispatch(EditorCommand::Reload {
        revision,
        discard_changes: false,
    })?)
}

fn rendered(session: &mut EditorSession, range: std::ops::Range<u32>) -> Result<Vec<Arc<Vec<u8>>>> {
    let revision = session.state().revision;
    range
        .map(|frame| Ok(session.render(revision, frame)?.rgba))
        .collect()
}

#[test]
fn a_changed_index_reaches_each_use_over_its_window() -> Result<()> {
    let film = reuse("[0,30) V1 act\n[30,45) V1 act in 10\n[45,50) V1 plate\n")?;
    let mut session = EditorSession::open(film.path())?;
    let before = rendered(&mut session, 0..50)?;

    // The session opened the film's own index. Its watcher follows the nested
    // one as well, and the settled write arrives as a change of its own accord.
    let index = film.path().join("act/composition.timeline");
    fs::write(
        &index,
        fs::read_to_string(&index)?.replace("[5,15) V2", "[5,12) V2"),
    )?;
    let deadline = Instant::now() + Duration::from_secs(10);
    let change = loop {
        if let Some(change) = session.poll_changes() {
            break change?;
        }
        ensure!(
            Instant::now() < deadline,
            "the watcher missed the nested index"
        );
        std::thread::sleep(Duration::from_millis(10));
    };
    // Three frames of badge go in each use: act frames 12 to 14, where each use shows them.
    assert_eq!(
        change["change"]["damage"]["picture"],
        json!({"kind": "ranges", "ranges": [[12, 15], [32, 35]]})
    );
    assert_eq!(change["change"]["damage"]["audio"]["kind"], "none");
    assert_eq!(
        change["change"]["timeline"]["occurrences"],
        json!([
            {"path": "V1:act@0/V2:badge@5", "ranges": [[5, 12]]},
            {"path": "V1:act@30/V2:badge@5", "ranges": [[30, 32]]},
        ])
    );
    assert_eq!(
        change["change"]["timeline"]["thumbnails"],
        json!([
            {"path": "V1:act@0", "ranges": [[12, 15]]},
            {"path": "V1:act@30", "ranges": [[32, 35]]},
        ])
    );
    let after = rendered(&mut session, 0..50)?;
    assert!(after == frames(film.path(), 0..50)?);
    for frame in 0..50 {
        let damaged = (12..15).contains(&frame) || (32..35).contains(&frame);
        assert!((after[frame] != before[frame]) == damaged, "frame {frame}");
    }

    // Another window of the same composition: the use reports it, and the rows
    // inside keep their addresses.
    let root = film.path().join("composition.timeline");
    let change = reload(&mut session, &root, "act in 10", "act in 11")?;
    assert_eq!(
        change["change"]["damage"]["picture"],
        json!({"kind": "ranges", "ranges": [[30, 45]]})
    );
    let paths: Vec<_> = change["change"]["timeline"]["occurrences"]
        .as_array()
        .unwrap()
        .iter()
        .map(|record| record["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        paths,
        [
            "V1:act@30",
            "V1:act@30/V1:moving@10",
            "V1:act@30/V2:badge@5"
        ]
    );
    assert!(rendered(&mut session, 0..50)? == frames(film.path(), 0..50)?);

    // A window that hides a row changes what the use lists. The report says it
    // cannot place the change, and the host reads the timeline again.
    let change = reload(&mut session, &root, "act in 11", "act in 12")?;
    assert_eq!(change["change"]["timeline"]["kind"], "unknown");
    assert!(rendered(&mut session, 0..50)? == frames(film.path(), 0..50)?);
    Ok(())
}

#[test]
fn selective_invalidation_on_signal_atlas_matches_a_fresh_open() -> Result<()> {
    let scratch = atlas()?;
    let film = scratch.path().join("film");
    let mut session = EditorSession::open(&film)?;
    let before = rendered(&mut session, 0..192)?;

    // An agent rewrites the nested edit: the analysis now shows the survey.
    let index = film.join("analysis/composition.timeline");
    let change = reload(&mut session, &index, "V1 ../sounding", "V1 ../survey")?;
    assert_eq!(
        change["change"]["damage"]["picture"],
        json!({"kind": "ranges", "ranges": [[64, 128]]})
    );
    let after = rendered(&mut session, 0..192)?;
    assert!(after == frames(&film, 0..192)?);
    assert!(after[..64] == before[..64] && after[128..] == before[128..]);
    assert!(after[64] != before[64] && after[127] != before[127]);
    Ok(())
}

/// Every file under a folder, without the lock files a save leaves beside an index.
fn tree(root: &Path) -> Result<std::collections::BTreeMap<PathBuf, Vec<u8>>> {
    fn visit(
        root: &Path,
        dir: &Path,
        out: &mut std::collections::BTreeMap<PathBuf, Vec<u8>>,
    ) -> Result<()> {
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if path.is_dir() {
                visit(root, &path, out)?;
            } else if path.extension().is_none_or(|extension| extension != "lock") {
                out.insert(path.strip_prefix(root)?.to_owned(), fs::read(&path)?);
            }
        }
        Ok(())
    }
    let mut out = Default::default();
    visit(root, root, &mut out)?;
    Ok(out)
}

fn changed_files(
    before: &Path,
    after: &std::collections::BTreeMap<PathBuf, Vec<u8>>,
) -> Result<Vec<String>> {
    let now = tree(before)?;
    ensure!(now.len() == after.len(), "a file appeared or went away");
    Ok(now
        .iter()
        .filter(|(path, bytes)| after.get(*path) != Some(*bytes))
        .map(|(path, _)| path.display().to_string())
        .collect())
}

fn revision(session: &EditorSession) -> u64 {
    session.state().revision
}

fn paths(records: &Value) -> Vec<&str> {
    records
        .as_array()
        .unwrap()
        .iter()
        .map(|record| record["path"].as_str().unwrap())
        .collect()
}

#[test]
fn an_edit_inside_a_use_rewrites_the_composition_and_reaches_every_use() -> Result<()> {
    let film = reuse("[0,30) V1 act\n[30,45) V1 act in 10\n[45,50) V1 plate\n")?;
    let index = film.path().join("act/composition.timeline");
    let original = fs::read_to_string(&index)?;
    let untouched = tree(film.path())?;
    let mut session = EditorSession::open(film.path())?;
    let before = rendered(&mut session, 0..50)?;

    // Enter the second use, which shows a window of the act. Its overlay track
    // is the act's own, so it can be switched there.
    let entered = session.dispatch(EditorCommand::EnterScope {
        revision: 0,
        scope: "V1:act@30".into(),
    })?;
    assert_eq!(
        entered["tracks"],
        json!([
            {"scope": "V1:act@30", "track": "V1", "enabled": true, "editable": false},
            {"scope": "V1:act@30", "track": "V2", "enabled": true, "editable": true},
        ])
    );
    session.dispatch(EditorCommand::Select {
        revision: 0,
        target: Some(serde_json::from_value(
            json!({"kind": "placement", "occurrence": "V1:act@0/V2:badge@5"}),
        )?),
        targets: None,
    })?;

    // Slide the badge from inside the second use. The row is the act's, so the
    // first use moves with it, and so does the selection made there.
    let slid = session.dispatch(EditorCommand::MovePlacement {
        revision: 0,
        occurrence: "V1:act@30/V2:badge@5".into(),
        start: Some(7),
        index: None,
        end: None,
        edge: None,
        track: None,
        mode: None,
    })?;
    assert_eq!(
        paths(&slid["change"]["timeline"]["occurrences"]),
        ["V1:act@0/V2:badge@7", "V1:act@30/V2:badge@7"]
    );
    assert_eq!(
        slid["state"]["selection"]["occurrence"],
        "V1:act@0/V2:badge@7"
    );
    assert_eq!(slid["state"]["scope"], "V1:act@30");
    // The slide is in its file as soon as it is made.
    assert_eq!(slid["state"]["dirty"], false);

    // Trim its end with a gesture from the first use. The limits are the act's
    // own: the badge may run to the act's end at 30, in either use.
    for (occurrence, frame) in [("V1:act@30/V2:badge@7", 31), ("V1:act@0/V2:badge@7", 11)] {
        let began = session.dispatch(EditorCommand::BeginPlacementMove {
            revision: revision(&session),
            occurrence: occurrence.into(),
            edge: Some(Edge::End),
            mode: None,
        })?;
        assert_eq!(
            began["placementMove"]["range"],
            json!([8, 30]),
            "{occurrence}"
        );
        let trimmed = session.dispatch(EditorCommand::UpdatePlacementMove {
            revision: revision(&session),
            start: None,
            index: None,
            end: Some(17),
            track: None,
        })?;
        assert_eq!(trimmed["change"], Value::Null);
        let trimmed = session.dispatch(EditorCommand::UpdatePlacementMove {
            revision: revision(&session),
            start: None,
            index: None,
            end: Some(12),
            track: None,
        })?;
        // The playhead parks on the last frame the badge keeps, act frame 11,
        // where the use it was held in shows that frame.
        assert_eq!(trimmed["state"]["frame"], frame, "{occurrence}");
        if frame == 31 {
            let cancelled = session.dispatch(EditorCommand::CancelPlacementMove {
                revision: revision(&session),
            })?;
            assert_eq!(cancelled["state"]["canUndo"], true);
        } else {
            session.dispatch(EditorCommand::FinishPlacementMove {
                revision: revision(&session),
            })?;
        }
    }

    // Reorder the act's two shots from the first use.
    let reordered = session.dispatch(EditorCommand::MovePlacement {
        revision: revision(&session),
        occurrence: "V1:act@0/V1:moving@10".into(),
        start: None,
        index: Some(0),
        end: None,
        edge: None,
        track: None,
        mode: None,
    })?;
    assert_eq!(reordered["state"]["scope"], "V1:act@30");
    let edited = rendered(&mut session, 0..50)?;
    assert!(edited != before);
    // Each edit is written as it is made, to the one index it changes.
    assert_eq!(
        changed_files(film.path(), &untouched)?,
        ["act/composition.timeline"]
    );

    // Three steps back is the film as it was, and it is clean again.
    for _ in 0..3 {
        session.dispatch(EditorCommand::Undo {
            revision: revision(&session),
        })?;
    }
    let state = session.state();
    assert!(!state.dirty && state.can_undo && state.can_redo);
    let selection = session.dispatch(EditorCommand::Undo {
        revision: state.revision,
    })?;
    assert_eq!(selection["state"]["revision"], state.revision);
    assert_eq!(selection["change"], Value::Null);
    assert!(session.state().selections.is_empty());
    assert!(!session.state().can_undo);
    assert!(rendered(&mut session, 0..50)? == before);
    assert!(changed_files(film.path(), &untouched)?.is_empty());
    for _ in 0..4 {
        session.dispatch(EditorCommand::Redo {
            revision: revision(&session),
        })?;
    }
    assert!(rendered(&mut session, 0..50)? == edited);

    // A save has nothing left to write.
    let saved = session.dispatch(EditorCommand::Save {
        revision: revision(&session),
    })?;
    assert_eq!(saved["dirty"], false);
    assert_eq!(
        changed_files(film.path(), &untouched)?,
        ["act/composition.timeline"]
    );
    let expected = original
        .replace("[0,10) V1 opening\n", "")
        .replace("[5,15) V2 ../shared/badge\n", "")
        .replace("[10,30) V1 moving\n", "[0,20) V1 moving\n")
        + "[7,12) V2 ../shared/badge\n[20,30) V1 opening\n";
    assert_eq!(fs::read_to_string(&index)?, expected);
    assert!(frames(film.path(), 0..50)? == edited);

    // Each index is watched. A write to the act's index from outside after an
    // edit to it is the last word on that file: the session reads it in, and
    // nothing is in conflict.
    session.dispatch(EditorCommand::SetTrackEnabled {
        revision: revision(&session),
        scope: "V1:act@30".into(),
        track: "V2".into(),
        enabled: false,
    })?;
    assert!(!session.state().dirty);
    assert!(fs::read_to_string(&index)?.contains("track V2 off"));
    let hidden = rendered(&mut session, 0..50)?;
    assert!(hidden[8] != edited[8] && hidden[30] != edited[30]);
    let outside = expected.replace("[7,12) V2", "[7,13) V2");
    fs::write(&index, &outside)?;
    let mut taken = None;
    for _ in 0..200 {
        taken = session.poll_changes();
        if taken.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let taken = taken.expect("the outside write is seen")?;
    assert_eq!(taken["state"]["dirty"], false);
    assert_eq!(taken["state"]["conflict"], false);
    assert_eq!(fs::read_to_string(&index)?, outside);
    // The track is on again, as the outside write has it.
    let shown = rendered(&mut session, 0..50)?;
    assert!(shown[8] == edited[8] && shown[12] != edited[12]);
    assert_eq!(
        fs::read_to_string(film.path().join("composition.timeline"))?,
        format!("{HEADER}[0,30) V1 act\n[30,45) V1 act in 10\n[45,50) V1 plate\n")
    );
    Ok(())
}

#[test]
fn slide_trim_and_reorder_inside_analysis_from_the_parent_film() -> Result<()> {
    let scratch = atlas()?;
    let film = scratch.path().join("film");
    // Give the analysis an edit of its own: two shots, a title over the cut, a cue.
    let index = film.join("analysis/composition.timeline");
    let header = "composition fps 24/1 size 960x540\n";
    fs::write(
        &index,
        format!(
            "{header}[0,24) V1 ../survey\n[8,40) V2 ../transmission\n[16,64) A1 ../assets/pings.wav in 16\n[24,64) V1 ../sounding\n"
        ),
    )?;
    let untouched = tree(&film)?;
    let mut session = EditorSession::open(&film)?;
    let before = rendered(&mut session, 60..130)?;

    let step = |session: &mut EditorSession, occurrence: &str, to: [Option<u32>; 3]| {
        session.dispatch(EditorCommand::MovePlacement {
            revision: revision(session),
            occurrence: occurrence.into(),
            start: to[0],
            index: to[1].map(|index| index as usize),
            end: to[2],
            edge: None,
            track: None,
            mode: None,
        })
    };
    let slid = step(
        &mut session,
        "V1:analysis@64/V2:transmission@8",
        [Some(4), None, None],
    )?;
    // The analysis starts at film frame 64, so its frames 4 to 39 are the film's 68 to 103.
    assert_eq!(
        slid["change"]["damage"]["picture"],
        json!({"kind": "ranges", "ranges": [[68, 104]]})
    );
    step(
        &mut session,
        "V1:analysis@64/V2:transmission@4",
        [None, None, Some(30)],
    )?;
    let cue = step(
        &mut session,
        "V1:analysis@64/A1:pings.wav@16",
        [Some(10), None, None],
    )?;
    assert_eq!(cue["change"]["damage"]["picture"]["kind"], "none");
    step(
        &mut session,
        "V1:analysis@64/V1:sounding@24",
        [None, Some(0), None],
    )?;
    let edited = rendered(&mut session, 60..130)?;
    assert!(edited != before);

    for _ in 0..4 {
        session.dispatch(EditorCommand::Undo {
            revision: revision(&session),
        })?;
    }
    assert!(!session.state().dirty);
    assert!(rendered(&mut session, 60..130)? == before);
    for _ in 0..4 {
        session.dispatch(EditorCommand::Redo {
            revision: revision(&session),
        })?;
    }
    session.dispatch(EditorCommand::Save {
        revision: revision(&session),
    })?;
    assert_eq!(
        changed_files(&film, &untouched)?,
        ["analysis/composition.timeline"]
    );
    assert_eq!(
        fs::read_to_string(&index)?,
        format!(
            "{header}[0,40) V1 ../sounding\n[4,30) V2 ../transmission\n[10,58) A1 ../assets/pings.wav in 16\n[40,64) V1 ../survey\n"
        )
    );
    assert!(frames(&film, 60..130)? == edited);
    Ok(())
}

/// Run the command line tool on a film, with an optional unsaved detail on stdin.
fn n4(
    arguments: &[&str],
    film: &Path,
    stdin: Option<&str>,
) -> Result<std::result::Result<Value, String>> {
    use std::io::Write;
    let mut child = Command::new(env!("CARGO_BIN_EXE_n4"))
        .arg(arguments[0])
        .arg(film)
        .args(&arguments[1..])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.unwrap_or_default().as_bytes())?;
    let output = child.wait_with_output()?;
    Ok(if output.status.success() {
        Ok(serde_json::from_slice(&output.stdout)?)
    } else {
        Err(String::from_utf8_lossy(&output.stderr).into_owned())
    })
}

#[test]
fn the_command_line_names_a_detail_by_its_path_from_the_opened_folder() -> Result<()> {
    let film = reuse("[0,30) V1 act\n[30,45) V1 act in 10\n[45,50) V1 plate\n")?;
    let root = film.path();
    let index = n4(&["validate"], root, None)?.unwrap();
    assert_eq!(
        index["detail_files"],
        json!({
            "act/moving": "act/moving.xml",
            "act/opening": "act/opening.xml",
            "plate": "plate.xml",
            "shared/badge": "shared/badge.xml",
        })
    );
    assert_eq!(index["warnings"], json!([]));

    // A pending detail is checked in every use of the composition that places it.
    let opening = r##"<sequence background="#405060"/>"##;
    let checked = n4(
        &["validate", "--detail", "act/opening"],
        root,
        Some(opening),
    )?;
    assert!(checked.is_ok(), "{checked:?}");
    let broken = n4(
        &["validate", "--detail", "act/opening"],
        root,
        Some("<sequence"),
    )?;
    assert!(broken.unwrap_err().contains("act/opening"));
    let unplaced = n4(&["validate", "--detail", "opening"], root, Some(opening))?;
    assert!(unplaced.unwrap_err().contains("is not placed in this film"));
    let read = n4(
        &["read-detail", "--detail", "act/opening", "--stdin"],
        root,
        Some(opening),
    )?
    .unwrap();
    assert_eq!(read["background"]["color"], json!([64, 80, 96]));

    // The same file is "opening" when the act is opened as the film.
    let alone = n4(&["validate"], &root.join("act"), None)?.unwrap();
    assert_eq!(alone["detail_files"]["opening"], "opening.xml");
    assert_eq!(
        alone["detail_files"]["../shared/badge"],
        "../shared/badge.xml"
    );

    let use_ = n4(&["inspect", "--placement", "V1:act@30"], root, None)?.unwrap();
    assert_eq!(use_["placement"]["in"], 10);
    assert_eq!(use_["definition"]["file"], "act/composition.timeline");
    assert_eq!(use_["uses"].as_array().map(Vec::len), Some(2));
    Ok(())
}
