#![cfg(all(feature = "host-audio", unix))]

use anyhow::Result;
use n4_engine::editor::{Edge, EditorCommand, EditorSession};
use serde_json::{Value, json};
use std::{fs, os::unix::fs::symlink, path::Path, sync::Arc, time::Instant};
use tempfile::TempDir;

const FRAMES: [u32; 6] = [4, 42, 60, 86, 100, 140];

/// Signal Atlas with its opening score shortened, so both sounds have room to slide.
fn atlas(edit: impl Fn(&str) -> String) -> Result<(TempDir, String)> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/signal-atlas");
    let temp = tempfile::tempdir()?;
    let text = fs::read_to_string(source.join("composition.n4"))?
        .replace("[0,128) A1 score", "[0,96) A1 score  # opening cue");
    let text = edit(&text);
    fs::write(temp.path().join("composition.n4"), &text)?;
    // Link the leaves and the assets. Copy the nested edit, which is a folder of its own.
    for entry in fs::read_dir(&source)? {
        let (path, name) = entry.map(|entry| (entry.path(), entry.file_name()))?;
        if path.join("composition.n4").is_file() {
            fs::create_dir(temp.path().join(&name))?;
            fs::copy(
                path.join("composition.n4"),
                temp.path().join(&name).join("composition.n4"),
            )?;
        } else if name != "composition.n4" {
            symlink(path.canonicalize()?, temp.path().join(&name))?;
        }
    }
    Ok((temp, text))
}

fn pictures(session: &mut EditorSession) -> Result<Vec<Arc<Vec<u8>>>> {
    let revision = session.state().revision;
    FRAMES
        .iter()
        .map(|&frame| Ok(session.render(revision, frame)?.rgba))
        .collect()
}

fn fresh(edit: impl Fn(&str) -> String) -> Result<Vec<Arc<Vec<u8>>>> {
    let (project, _) = atlas(edit)?;
    pictures(&mut EditorSession::open(
        &project.path().join("composition.n4"),
    )?)
}

fn slid(text: &str) -> String {
    text.replace(
        "[0,56) V2 transmission\n[0,96) A1 score  # opening cue\n",
        "[0,96) A1 score  # opening cue\n[8,64) V2 transmission\n",
    )
}

fn revision(session: &EditorSession) -> u64 {
    session.state().revision
}

#[test]
fn an_overlay_slide_is_one_row_one_undo_step_and_survives_reopen() -> Result<()> {
    let (project, original) = atlas(str::to_owned)?;
    let master = project.path().join("composition.n4");
    let mut session = EditorSession::open(&master)?;
    session.dispatch(EditorCommand::Seek { frame: 42 })?;
    let before = pictures(&mut session)?;
    let expected = fresh(slid)?;
    assert_ne!(before, expected);

    session.dispatch(EditorCommand::Select {
        revision: 0,
        target: serde_json::from_value(
            json!({"kind": "placement", "occurrence": "V2:transmission@0"}),
        )?,
    })?;
    let began = session.dispatch(EditorCommand::BeginPlacementMove {
        revision: 0,
        occurrence: "V2:transmission@0".into(),
        edge: None,
    })?;
    assert_eq!(
        began["placementMove"],
        json!({"kind": "slide", "occurrence": "V2:transmission@0", "from": 0, "range": [0, 72]})
    );
    let busy = session
        .dispatch(EditorCommand::Undo { revision: 0 })
        .unwrap_err();
    assert_eq!(busy.code, "gestureActive");

    let mut slowest = 0.0f64;
    let mut last = Value::Null;
    for start in [3, 5, 8] {
        let clock = Instant::now();
        last = session.dispatch(EditorCommand::UpdatePlacementMove {
            revision: revision(&session),
            start: Some(start),
            index: None,
            end: None,
        })?;
        slowest = slowest.max(clock.elapsed().as_secs_f64() * 1e3);
    }
    eprintln!("slowest placement move install: {slowest:.1} ms");
    // Each step reports damage against the position before it, here [5,61).
    assert_eq!(
        last["change"]["damage"],
        json!({"picture": {"kind": "ranges", "ranges": [[5, 64]]}, "audio": {"kind": "none"}})
    );
    // The slide is a known change, so a host keeps every other filmstrip.
    let span = json!([{"path": "V2:transmission@8", "ranges": [[8, 64]]}]);
    assert_eq!(
        last["change"]["timeline"],
        json!({"kind": "known", "occurrences": span, "thumbnails": span})
    );
    assert_eq!(
        last["state"]["selection"],
        json!({"kind": "placement", "occurrence": "V2:transmission@8"})
    );
    assert_eq!(
        last["state"]["placementMove"]["occurrence"],
        "V2:transmission@8"
    );
    assert_eq!(pictures(&mut session)?, expected);

    // A position the reader rejects leaves the last accepted one in place.
    let at = revision(&session);
    let rejected = session
        .dispatch(EditorCommand::UpdatePlacementMove {
            revision: at,
            start: Some(100),
            index: None,
            end: None,
        })
        .unwrap_err();
    assert_eq!(rejected.code, "operationFailed");
    assert!(rejected.message.contains("overlapping V2"), "{rejected}");
    assert_eq!(revision(&session), at);

    // Back at the first position the working text is the original again.
    let home = session.dispatch(EditorCommand::UpdatePlacementMove {
        revision: at,
        start: Some(0),
        index: None,
        end: None,
    })?;
    assert_eq!(home["state"]["dirty"], false);
    assert_eq!(pictures(&mut session)?, before);
    session.dispatch(EditorCommand::UpdatePlacementMove {
        revision: revision(&session),
        start: Some(8),
        index: None,
        end: None,
    })?;
    let finished = session.dispatch(EditorCommand::FinishPlacementMove {
        revision: revision(&session),
    })?;
    assert_eq!(finished["placementMove"], Value::Null);
    assert_eq!(finished["canUndo"], true);
    assert_eq!(fs::read_to_string(&master)?, original);

    // The whole drag is one step.
    let undone = session.dispatch(EditorCommand::Undo {
        revision: revision(&session),
    })?;
    assert_eq!(undone["state"]["canUndo"], false);
    assert_eq!(undone["state"]["dirty"], false);
    assert_eq!(pictures(&mut session)?, before);
    session.dispatch(EditorCommand::Redo {
        revision: revision(&session),
    })?;
    assert_eq!(pictures(&mut session)?, expected);
    session.dispatch(EditorCommand::Save {
        revision: revision(&session),
    })?;
    assert_eq!(fs::read_to_string(&master)?, slid(&original));

    drop(session);
    let mut reopened = EditorSession::open(&master)?;
    assert!(!reopened.state().dirty && !reopened.state().can_undo);
    assert_eq!(pictures(&mut reopened)?, expected);
    Ok(())
}

#[test]
fn a_sound_slide_changes_only_the_mix_and_a_cancelled_drag_changes_nothing() -> Result<()> {
    let (project, original) = atlas(str::to_owned)?;
    let master = project.path().join("composition.n4");
    let mut session = EditorSession::open(&master)?;
    let before = pictures(&mut session)?;

    let unsupported = session
        .dispatch(EditorCommand::MovePlacement {
            revision: 0,
            occurrence: "V1:survey@0".into(),
            start: Some(4),
            index: None,
            end: None,
        })
        .unwrap_err();
    assert_eq!(unsupported.code, "unsupportedPlacement");
    let overrun = session
        .dispatch(EditorCommand::MovePlacement {
            revision: 0,
            occurrence: "A1:score@0".into(),
            start: Some(40),
            index: None,
            end: None,
        })
        .unwrap_err();
    assert!(overrun.message.contains("overlapping A1"), "{overrun}");
    assert_eq!(revision(&session), 0);

    let moved = session.dispatch(EditorCommand::MovePlacement {
        revision: 0,
        occurrence: "A1:score@0".into(),
        start: Some(16),
        index: None,
        end: None,
    })?;
    assert_eq!(
        moved["change"]["damage"],
        json!({"picture": {"kind": "none"}, "audio": {"kind": "ranges", "ranges": [[0, 112]]}})
    );
    assert_eq!(pictures(&mut session)?, before);
    let same = session.dispatch(EditorCommand::MovePlacement {
        revision: 1,
        occurrence: "A1:score@16".into(),
        start: Some(16),
        index: None,
        end: None,
    })?;
    assert_eq!(same["change"], Value::Null);

    let began = session.dispatch(EditorCommand::BeginPlacementMove {
        revision: 1,
        occurrence: "A1:reprise@128".into(),
        edge: None,
    })?;
    assert_eq!(began["placementMove"]["range"], json!([112, 128]));
    session.dispatch(EditorCommand::UpdatePlacementMove {
        revision: 1,
        start: Some(120),
        index: None,
        end: None,
    })?;
    let cancelled = session.dispatch(EditorCommand::CancelPlacementMove { revision: 2 })?;
    assert_eq!(cancelled["state"]["placementMove"], Value::Null);
    session.dispatch(EditorCommand::Save { revision: 3 })?;
    assert_eq!(
        fs::read_to_string(&master)?,
        original.replace("[0,96) A1 score", "[16,112) A1 score")
    );
    // The cancelled drag left no step of its own: one undo returns to the opening state.
    let undone = session.dispatch(EditorCommand::Undo { revision: 3 })?;
    assert_eq!(undone["state"]["canUndo"], false);
    Ok(())
}

#[test]
fn an_external_write_during_a_drag_keeps_the_draft_and_the_way_back() -> Result<()> {
    let (project, original) = atlas(str::to_owned)?;
    let master = project.path().join("composition.n4");
    let mut session = EditorSession::open(&master)?;
    session.dispatch(EditorCommand::BeginPlacementMove {
        revision: 0,
        occurrence: "V2:transmission@0".into(),
        edge: None,
    })?;
    session.dispatch(EditorCommand::UpdatePlacementMove {
        revision: 0,
        start: Some(8),
        index: None,
        end: None,
    })?;
    let external = original.replace("[128,192) A1 reprise", "[130,192) A1 reprise");
    fs::write(&master, &external)?;
    let conflict = session
        .dispatch(EditorCommand::UpdatePlacementMove {
            revision: 1,
            start: Some(12),
            index: None,
            end: None,
        })
        .unwrap_err();
    assert_eq!(conflict.code, "diskConflict");
    let cancel = session
        .dispatch(EditorCommand::CancelPlacementMove { revision: 1 })
        .unwrap_err();
    assert_eq!(cancel.code, "diskConflict");
    let state = session.state();
    assert!(state.conflict && state.dirty && state.can_undo);
    assert!(state.placement_move.is_none());
    assert_eq!(fs::read_to_string(&master)?, external);
    Ok(())
}

fn reordered(text: &str) -> String {
    text.replace(
        "[0,64) V1 survey\n[0,56) V2 transmission\n[0,96) A1 score  # opening cue\n[64,128) V1 analysis\n",
        "[0,64) V1 analysis\n[0,56) V2 transmission\n[0,96) A1 score  # opening cue\n[64,128) V1 survey\n",
    )
}

#[test]
fn a_shot_reorder_carries_its_nested_edit_and_leaves_overlays_and_sound_in_film_time() -> Result<()>
{
    let (project, original) = atlas(str::to_owned)?;
    let master = project.path().join("composition.n4");
    let mut session = EditorSession::open(&master)?;
    session.dispatch(EditorCommand::Seek { frame: 42 })?;
    let before = pictures(&mut session)?;
    let expected = fresh(reordered)?;
    assert_ne!(reordered(&original), original);
    assert_ne!(before, expected);

    // Stand inside the shot that is about to move, with its nested shot selected.
    session.dispatch(EditorCommand::EnterScope {
        revision: 0,
        scope: "V1:analysis@64".into(),
    })?;
    session.dispatch(EditorCommand::Select {
        revision: 0,
        target: serde_json::from_value(
            json!({"kind": "placement", "occurrence": "V1:analysis@64/V1:sounding@0"}),
        )?,
    })?;
    let wrong = session
        .dispatch(EditorCommand::MovePlacement {
            revision: 0,
            occurrence: "V1:analysis@64".into(),
            start: Some(0),
            index: None,
            end: None,
        })
        .unwrap_err();
    assert_eq!(wrong.code, "unsupportedPlacement");
    let began = session.dispatch(EditorCommand::BeginPlacementMove {
        revision: 0,
        occurrence: "V1:analysis@64".into(),
        edge: None,
    })?;
    assert_eq!(
        began["placementMove"],
        json!({"kind": "reorder", "occurrence": "V1:analysis@64", "from": 1, "range": [0, 2]})
    );
    let mixed = session
        .dispatch(EditorCommand::UpdatePlacementMove {
            revision: 0,
            start: Some(0),
            index: None,
            end: None,
        })
        .unwrap_err();
    assert_eq!(mixed.code, "invalidRequest");

    // To the end, then to the front: each step starts from the first master.
    let last = session.dispatch(EditorCommand::UpdatePlacementMove {
        revision: 0,
        start: None,
        index: Some(2),
        end: None,
    })?;
    assert_eq!(
        last["state"]["placementMove"]["occurrence"],
        "V1:analysis@128"
    );
    let clock = Instant::now();
    let front = session.dispatch(EditorCommand::UpdatePlacementMove {
        revision: 1,
        start: None,
        index: Some(0),
        end: None,
    })?;
    eprintln!(
        "shot reorder install: {:.1} ms",
        clock.elapsed().as_secs_f64() * 1e3
    );
    assert_eq!(front["state"]["scope"], "V1:analysis@0");
    assert_eq!(
        front["state"]["selection"],
        json!({"kind": "placement", "occurrence": "V1:analysis@0/V1:sounding@0"})
    );
    // Against the end position the middle slot holds the same survey without
    // its camera cuts, so only the frames of the close camera differ there.
    assert_eq!(
        front["change"]["damage"],
        json!({
            "picture": {"kind": "ranges", "ranges": [[0, 64], [76, 112], [128, 192]]},
            "audio": {"kind": "none"}
        })
    );
    assert_eq!(front["change"]["timeline"]["kind"], "known");
    assert_eq!(pictures(&mut session)?, expected);

    let home = session.dispatch(EditorCommand::UpdatePlacementMove {
        revision: 2,
        start: None,
        index: Some(1),
        end: None,
    })?;
    assert_eq!(home["state"]["dirty"], false);
    assert_eq!(home["state"]["scope"], "V1:analysis@64");
    assert_eq!(pictures(&mut session)?, before);
    let again = session.dispatch(EditorCommand::UpdatePlacementMove {
        revision: 3,
        start: None,
        index: Some(0),
        end: None,
    })?;
    // From the first order only the two shots that traded places are named.
    let moved = json!([
        {"path": "V1:analysis@0", "ranges": [[0, 64]]},
        {"path": "V1:survey@64", "ranges": [[64, 128]]},
    ]);
    assert_eq!(again["change"]["timeline"]["occurrences"], moved);
    assert_eq!(
        again["change"]["damage"]["picture"],
        json!({"kind": "ranges", "ranges": [[0, 128]]})
    );
    session.dispatch(EditorCommand::FinishPlacementMove { revision: 4 })?;
    assert_eq!(fs::read_to_string(&master)?, original);

    let undone = session.dispatch(EditorCommand::Undo { revision: 4 })?;
    assert_eq!(undone["state"]["canUndo"], false);
    assert_eq!(pictures(&mut session)?, before);
    session.dispatch(EditorCommand::Redo { revision: 5 })?;
    session.dispatch(EditorCommand::Save { revision: 6 })?;
    assert_eq!(fs::read_to_string(&master)?, reordered(&original));

    // Two uses of one detail trade addresses in a single edit. The selection follows its shot.
    session.dispatch(EditorCommand::EnterScope {
        revision: 6,
        scope: "root".into(),
    })?;
    session.dispatch(EditorCommand::Select {
        revision: 6,
        target: serde_json::from_value(
            json!({"kind": "placement", "occurrence": "V1:survey@128"}),
        )?,
    })?;
    let traded = session.dispatch(EditorCommand::MovePlacement {
        revision: 6,
        occurrence: "V1:survey@128".into(),
        start: None,
        index: Some(1),
        end: None,
    })?;
    assert_eq!(
        traded["state"]["selection"],
        json!({"kind": "placement", "occurrence": "V1:survey@64"})
    );
    drop(session);
    let mut reopened = EditorSession::open(&master)?;
    assert_eq!(pictures(&mut reopened)?, expected);
    Ok(())
}

#[test]
fn a_tail_trim_parks_on_the_edge_and_damages_only_the_tail() -> Result<()> {
    let (project, original) = atlas(str::to_owned)?;
    let master = project.path().join("composition.n4");
    let mut session = EditorSession::open(&master)?;
    session.dispatch(EditorCommand::Seek { frame: 20 })?;
    let before = pictures(&mut session)?;
    let shorter = |text: &str| text.replace("[0,56) V2 transmission", "[0,40) V2 transmission");
    let expected = fresh(shorter)?;
    assert_ne!(before, expected);

    let whole = session
        .dispatch(EditorCommand::BeginPlacementMove {
            revision: 0,
            occurrence: "V1:survey@0".into(),
            edge: Some(Edge::End),
        })
        .unwrap_err();
    assert_eq!(whole.code, "unsupportedPlacement");
    let began = session.dispatch(EditorCommand::BeginPlacementMove {
        revision: 0,
        occurrence: "V2:transmission@0".into(),
        edge: Some(Edge::End),
    })?;
    assert_eq!(
        began["placementMove"],
        json!({"kind": "trim", "occurrence": "V2:transmission@0", "from": 56, "range": [1, 128]})
    );
    let trim = |session: &mut EditorSession, end| {
        session.dispatch(EditorCommand::UpdatePlacementMove {
            revision: revision(session),
            start: None,
            index: None,
            end: Some(end),
        })
    };

    // The playhead rides the last frame the overlay keeps.
    let cut = trim(&mut session, 40)?;
    assert_eq!(cut["state"]["frame"], 39);
    assert_eq!(
        cut["change"]["damage"],
        json!({"picture": {"kind": "ranges", "ranges": [[40, 56]]}, "audio": {"kind": "none"}})
    );
    let span = |end| json!([{"path": "V2:transmission@0", "ranges": [[0, end]]}]);
    assert_eq!(
        cut["change"]["timeline"],
        json!({"kind": "known", "occurrences": span(40), "thumbnails": []})
    );
    assert_eq!(pictures(&mut session)?, expected);

    // A longer tail has new samples only where it grew.
    let grown = trim(&mut session, 70)?;
    assert_eq!(grown["state"]["frame"], 69);
    assert_eq!(
        grown["change"]["timeline"],
        json!({
            "kind": "known",
            "occurrences": span(70),
            "thumbnails": [{"path": "V2:transmission@0", "ranges": [[40, 70]]}],
        })
    );
    let blocked = trim(&mut session, 130).unwrap_err();
    assert!(blocked.message.contains("overlapping V2"), "{blocked}");
    assert_eq!(session.state().frame, 69);
    let wrong = session
        .dispatch(EditorCommand::UpdatePlacementMove {
            revision: revision(&session),
            start: Some(4),
            index: None,
            end: None,
        })
        .unwrap_err();
    assert_eq!(wrong.code, "invalidRequest");

    // Cancel restores the overlay and the playhead.
    let cancelled = session.dispatch(EditorCommand::CancelPlacementMove {
        revision: revision(&session),
    })?;
    assert_eq!(cancelled["state"]["frame"], 20);
    assert_eq!(cancelled["state"]["dirty"], false);
    assert_eq!(pictures(&mut session)?, before);

    // As one edit the playhead stays where it is.
    session.dispatch(EditorCommand::Seek { frame: 20 })?;
    let once = session.dispatch(EditorCommand::MovePlacement {
        revision: revision(&session),
        occurrence: "V2:transmission@0".into(),
        start: None,
        index: None,
        end: Some(40),
    })?;
    assert_eq!(once["state"]["frame"], 20);
    let sound = session.dispatch(EditorCommand::MovePlacement {
        revision: revision(&session),
        occurrence: "A1:score@0".into(),
        start: None,
        index: None,
        end: Some(64),
    })?;
    assert_eq!(
        sound["change"]["damage"],
        json!({"picture": {"kind": "none"}, "audio": {"kind": "ranges", "ranges": [[0, 96]]}})
    );
    session.dispatch(EditorCommand::Save {
        revision: revision(&session),
    })?;
    assert_eq!(
        fs::read_to_string(&master)?,
        shorter(&original).replace("[0,96) A1 score", "[0,64) A1 score")
    );
    session.dispatch(EditorCommand::Undo {
        revision: revision(&session),
    })?;
    let undone = session.dispatch(EditorCommand::Undo {
        revision: revision(&session),
    })?;
    assert_eq!(undone["state"]["canUndo"], false);
    assert_eq!(pictures(&mut session)?, before);
    Ok(())
}

#[test]
fn a_sound_cannot_be_trimmed_past_the_end_of_its_source() -> Result<()> {
    // The reprise reads the last 64 frames of an eight-second source.
    let (project, _) = atlas(str::to_owned)?;
    let mut session = EditorSession::open(&project.path().join("composition.n4"))?;
    session.dispatch(EditorCommand::MovePlacement {
        revision: 0,
        occurrence: "A1:reprise@128".into(),
        start: Some(120),
        index: None,
        end: None,
    })?;
    // The handle stops where the source ends, eight frames short of the picture.
    let began = session.dispatch(EditorCommand::BeginPlacementMove {
        revision: 1,
        occurrence: "A1:reprise@120".into(),
        edge: Some(Edge::End),
    })?;
    assert_eq!(began["placementMove"]["range"], json!([121, 184]));
    session.dispatch(EditorCommand::CancelPlacementMove { revision: 1 })?;
    let overrun = session.dispatch(EditorCommand::MovePlacement {
        revision: 1,
        occurrence: "A1:reprise@120".into(),
        start: None,
        index: None,
        end: Some(192),
    });
    let overrun = overrun.unwrap_err();
    assert!(overrun.message.contains("audio trim exceeds"), "{overrun}");
    assert_eq!(revision(&session), 1);
    Ok(())
}
