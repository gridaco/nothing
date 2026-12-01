#![cfg(all(feature = "host-audio", unix))]

use anyhow::Result;
use n4_engine::editor::{Edge, EditorCommand, EditorSession, Saving, TrimMode};
use serde_json::{Value, json};
use std::{fs, os::unix::fs::symlink, path::Path, sync::Arc, time::Instant};
use tempfile::TempDir;

const FRAMES: [u32; 6] = [4, 42, 60, 86, 100, 140];

/// Signal Atlas with its opening score shortened, so both sounds have room to slide.
fn atlas(edit: impl Fn(&str) -> String) -> Result<(TempDir, String)> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/signal-atlas");
    let temp = tempfile::tempdir()?;
    let text = fs::read_to_string(source.join("composition.timeline"))?.replace(
        "[0,128) A1 assets/pings.wav",
        "[0,96) A1 assets/pings.wav  # opening cue",
    );
    let text = edit(&text);
    fs::write(temp.path().join("composition.timeline"), &text)?;
    // Link the leaves and the assets. Copy the nested edit, which is a folder of its own.
    for entry in fs::read_dir(&source)? {
        let (path, name) = entry.map(|entry| (entry.path(), entry.file_name()))?;
        if path.join("composition.timeline").is_file() {
            fs::create_dir(temp.path().join(&name))?;
            fs::copy(
                path.join("composition.timeline"),
                temp.path().join(&name).join("composition.timeline"),
            )?;
        } else if name != "composition.timeline" {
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
        &project.path().join("composition.timeline"),
    )?)
}

fn slid(text: &str) -> String {
    text.replace(
        "[0,56) V2 transmission\n[0,96) A1 assets/pings.wav  # opening cue\n",
        "[0,96) A1 assets/pings.wav  # opening cue\n[8,64) V2 transmission\n",
    )
}

fn revision(session: &EditorSession) -> u64 {
    session.state().revision
}

#[test]
fn an_overlay_slide_is_one_row_one_undo_step_and_survives_reopen() -> Result<()> {
    let (project, original) = atlas(str::to_owned)?;
    let master = project.path().join("composition.timeline");
    let mut session = EditorSession::open(&master)?;
    session.dispatch(EditorCommand::Seek { frame: 42 })?;
    let before = pictures(&mut session)?;
    let expected = fresh(slid)?;
    assert_ne!(before, expected);

    session.dispatch(EditorCommand::Select {
        revision: 0,
        target: Some(serde_json::from_value(
            json!({"kind": "placement", "occurrence": "V2:transmission@0"}),
        )?),
        targets: None,
    })?;
    let began = session.dispatch(EditorCommand::BeginPlacementMove {
        revision: 0,
        occurrence: "V2:transmission@0".into(),
        edge: None,
        mode: None,
    })?;
    assert_eq!(
        began["placementMove"],
        json!({"kind": "slide", "occurrence": "V2:transmission@0", "track": "V2", "from": 0, "range": [0, 136]})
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
            track: None,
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

    // Over the second badge its own track is taken, so it lands on the next
    // free one. Nothing is overwritten, and the selection follows it there.
    let hopped = session.dispatch(EditorCommand::UpdatePlacementMove {
        revision: revision(&session),
        start: Some(100),
        index: None,
        end: None,
        track: None,
    })?;
    let lifted = &hopped["state"]["placementMove"];
    assert_eq!(lifted["occurrence"], "V3:transmission@100");
    assert_eq!(lifted["track"], "V3");
    assert_eq!(
        hopped["state"]["selection"]["occurrence"],
        "V3:transmission@100"
    );
    assert_eq!(hopped["change"]["timeline"]["kind"], "known");
    // A track that is named is taken as asked. The reader refuses the overlap
    // and the last accepted position stays.
    let at = revision(&session);
    let rejected = session
        .dispatch(EditorCommand::UpdatePlacementMove {
            revision: at,
            start: Some(110),
            index: None,
            end: None,
            track: Some("V2".into()),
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
        track: None,
    })?;
    assert_eq!(home["state"]["dirty"], false);
    assert_eq!(pictures(&mut session)?, before);
    session.dispatch(EditorCommand::UpdatePlacementMove {
        revision: revision(&session),
        start: Some(8),
        index: None,
        end: None,
        track: None,
    })?;
    let finished = session.dispatch(EditorCommand::FinishPlacementMove {
        revision: revision(&session),
    })?;
    assert_eq!(finished["placementMove"], Value::Null);
    assert_eq!(finished["canUndo"], true);
    // The drag is written when it is let go, and no step of it before.
    assert_eq!(fs::read_to_string(&master)?, slid(&original));

    // The whole drag is one step.
    let undone = session.dispatch(EditorCommand::Undo {
        revision: revision(&session),
    })?;
    assert_eq!(undone["state"]["canUndo"], true);
    assert_eq!(
        undone["state"]["selection"],
        json!({"kind": "placement", "occurrence": "V2:transmission@0"})
    );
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
    let master = project.path().join("composition.timeline");
    let mut session = EditorSession::open(&master)?;
    let before = pictures(&mut session)?;

    let unsupported = session
        .dispatch(EditorCommand::MovePlacement {
            revision: 0,
            occurrence: "V1:survey@0".into(),
            start: Some(4),
            index: None,
            end: None,
            edge: None,
            track: None,
            mode: None,
        })
        .unwrap_err();
    assert_eq!(unsupported.code, "unsupportedPlacement");
    let overrun = session
        .dispatch(EditorCommand::MovePlacement {
            revision: 0,
            occurrence: "A1:pings.wav@0".into(),
            start: Some(40),
            index: None,
            end: None,
            edge: None,
            track: Some("A1".into()),
            mode: None,
        })
        .unwrap_err();
    assert!(overrun.message.contains("overlapping A1"), "{overrun}");
    assert_eq!(revision(&session), 0);

    let moved = session.dispatch(EditorCommand::MovePlacement {
        revision: 0,
        occurrence: "A1:pings.wav@0".into(),
        start: Some(16),
        index: None,
        end: None,
        edge: None,
        track: None,
        mode: None,
    })?;
    assert_eq!(
        moved["change"]["damage"],
        json!({"picture": {"kind": "none"}, "audio": {"kind": "ranges", "ranges": [[0, 112]]}})
    );
    assert_eq!(pictures(&mut session)?, before);
    let same = session.dispatch(EditorCommand::MovePlacement {
        revision: 1,
        occurrence: "A1:pings.wav@16".into(),
        start: Some(16),
        index: None,
        end: None,
        edge: None,
        track: None,
        mode: None,
    })?;
    assert_eq!(same["change"], Value::Null);

    let began = session.dispatch(EditorCommand::BeginPlacementMove {
        revision: 1,
        occurrence: "A1:pings.wav@128".into(),
        edge: None,
        mode: None,
    })?;
    // A sound may go anywhere in the film. Where its track is taken it lands on another.
    assert_eq!(began["placementMove"]["range"], json!([0, 128]));
    session.dispatch(EditorCommand::UpdatePlacementMove {
        revision: 1,
        start: Some(120),
        index: None,
        end: None,
        track: None,
    })?;
    let cancelled = session.dispatch(EditorCommand::CancelPlacementMove { revision: 2 })?;
    assert_eq!(cancelled["state"]["placementMove"], Value::Null);
    session.dispatch(EditorCommand::Save { revision: 3 })?;
    assert_eq!(
        fs::read_to_string(&master)?,
        original.replace("[0,96) A1 assets/pings.wav", "[16,112) A1 assets/pings.wav")
    );
    // The cancelled drag left no step of its own: one undo returns to the opening state.
    let undone = session.dispatch(EditorCommand::Undo { revision: 3 })?;
    assert_eq!(undone["state"]["canUndo"], false);
    Ok(())
}

#[test]
fn an_external_write_during_a_drag_keeps_the_draft_and_the_way_back() -> Result<()> {
    let (project, original) = atlas(str::to_owned)?;
    let master = project.path().join("composition.timeline");
    // A host that keeps a draft until Save. A session that writes as it goes
    // takes the change in instead.
    let mut session = EditorSession::open_saving(&master, Saving::Manual)?;
    session.dispatch(EditorCommand::BeginPlacementMove {
        revision: 0,
        occurrence: "V2:transmission@0".into(),
        edge: None,
        mode: None,
    })?;
    session.dispatch(EditorCommand::UpdatePlacementMove {
        revision: 0,
        start: Some(8),
        index: None,
        end: None,
        track: None,
    })?;
    let external = original.replace(
        "[128,192) A1 assets/pings.wav in 128",
        "[130,192) A1 assets/pings.wav in 128",
    );
    fs::write(&master, &external)?;
    let conflict = session
        .dispatch(EditorCommand::UpdatePlacementMove {
            revision: 1,
            start: Some(12),
            index: None,
            end: None,
            track: None,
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
        "[0,64) V1 survey\n[0,56) V2 transmission\n[0,96) A1 assets/pings.wav  # opening cue\n[64,128) V1 analysis\n",
        "[0,64) V1 analysis\n[0,56) V2 transmission\n[0,96) A1 assets/pings.wav  # opening cue\n[64,128) V1 survey\n",
    )
}

#[test]
fn a_shot_reorder_carries_its_nested_edit_and_leaves_overlays_and_sound_in_film_time() -> Result<()>
{
    let (project, original) = atlas(str::to_owned)?;
    let master = project.path().join("composition.timeline");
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
        target: Some(serde_json::from_value(
            json!({"kind": "placement", "occurrence": "V1:analysis@64/V1:sounding@0"}),
        )?),
        targets: None,
    })?;
    let wrong = session
        .dispatch(EditorCommand::MovePlacement {
            revision: 0,
            occurrence: "V1:analysis@64".into(),
            start: Some(0),
            index: None,
            end: None,
            edge: None,
            track: None,
            mode: None,
        })
        .unwrap_err();
    assert_eq!(wrong.code, "unsupportedPlacement");
    let began = session.dispatch(EditorCommand::BeginPlacementMove {
        revision: 0,
        occurrence: "V1:analysis@64".into(),
        edge: None,
        mode: None,
    })?;
    assert_eq!(
        began["placementMove"],
        json!({"kind": "reorder", "occurrence": "V1:analysis@64", "track": "V1", "from": 1, "range": [0, 2]})
    );
    let mixed = session
        .dispatch(EditorCommand::UpdatePlacementMove {
            revision: 0,
            start: Some(0),
            index: None,
            end: None,
            track: None,
        })
        .unwrap_err();
    assert_eq!(mixed.code, "invalidRequest");

    // To the end, then to the front: each step starts from the first master.
    let last = session.dispatch(EditorCommand::UpdatePlacementMove {
        revision: 0,
        start: None,
        index: Some(2),
        end: None,
        track: None,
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
        track: None,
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
        track: None,
    })?;
    assert_eq!(home["state"]["dirty"], false);
    assert_eq!(home["state"]["scope"], "V1:analysis@64");
    assert_eq!(pictures(&mut session)?, before);
    let again = session.dispatch(EditorCommand::UpdatePlacementMove {
        revision: 3,
        start: None,
        index: Some(0),
        end: None,
        track: None,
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
    assert_eq!(fs::read_to_string(&master)?, reordered(&original));

    let undone = session.dispatch(EditorCommand::Undo { revision: 4 })?;
    assert_eq!(undone["state"]["scope"], "V1:analysis@64");
    assert_eq!(
        undone["state"]["selection"],
        json!({"kind": "placement", "occurrence": "V1:analysis@64/V1:sounding@0"})
    );
    assert_eq!(pictures(&mut session)?, before);
    let redone = session.dispatch(EditorCommand::Redo { revision: 5 })?;
    assert_eq!(redone["state"]["scope"], "V1:analysis@0");
    assert_eq!(
        redone["state"]["selection"],
        json!({"kind": "placement", "occurrence": "V1:analysis@0/V1:sounding@0"})
    );
    session.dispatch(EditorCommand::Save { revision: 6 })?;
    assert_eq!(fs::read_to_string(&master)?, reordered(&original));

    // Two uses of one detail trade addresses in a single edit. The selection follows its shot.
    session.dispatch(EditorCommand::EnterScope {
        revision: 6,
        scope: "root".into(),
    })?;
    session.dispatch(EditorCommand::Select {
        revision: 6,
        target: Some(serde_json::from_value(
            json!({"kind": "placement", "occurrence": "V1:survey@128"}),
        )?),
        targets: None,
    })?;
    let traded = session.dispatch(EditorCommand::MovePlacement {
        revision: 6,
        occurrence: "V1:survey@128".into(),
        start: None,
        index: Some(1),
        end: None,
        edge: None,
        track: None,
        mode: None,
    })?;
    assert_eq!(
        traded["state"]["selection"],
        json!({"kind": "placement", "occurrence": "V1:survey@64"})
    );
    // Taken back, the film on disk is the one before the trade.
    let undone = session.dispatch(EditorCommand::Undo {
        revision: revision(&session),
    })?;
    assert_eq!(
        undone["state"]["selection"],
        json!({"kind": "placement", "occurrence": "V1:survey@128"})
    );
    drop(session);
    let mut reopened = EditorSession::open(&master)?;
    assert_eq!(pictures(&mut reopened)?, expected);
    Ok(())
}

#[test]
fn a_tail_trim_parks_on_the_edge_and_damages_only_the_tail() -> Result<()> {
    let (project, original) = atlas(str::to_owned)?;
    let master = project.path().join("composition.timeline");
    let mut session = EditorSession::open(&master)?;
    session.dispatch(EditorCommand::Seek { frame: 20 })?;
    let before = pictures(&mut session)?;
    let shorter = |text: &str| text.replace("[0,56) V2 transmission", "[0,40) V2 transmission");
    let expected = fresh(shorter)?;
    assert_ne!(before, expected);

    // The end of a shot that touches the next is their cut. The analysis has
    // nothing before its first frame, so this cut only rolls later.
    let cut = session.dispatch(EditorCommand::BeginPlacementMove {
        revision: 0,
        occurrence: "V1:survey@0".into(),
        edge: Some(Edge::End),
        mode: Some(TrimMode::Roll),
    })?;
    assert_eq!(
        cut["placementMove"],
        json!({"kind": "roll", "edge": "end", "occurrence": "V1:survey@0", "track": "V1", "from": 64, "range": [64, 127]})
    );
    session.dispatch(EditorCommand::CancelPlacementMove { revision: 0 })?;
    let began = session.dispatch(EditorCommand::BeginPlacementMove {
        revision: 0,
        occurrence: "V2:transmission@0".into(),
        edge: Some(Edge::End),
        mode: None,
    })?;
    assert_eq!(
        began["placementMove"],
        json!({"kind": "trim", "edge": "end", "occurrence": "V2:transmission@0", "track": "V2", "from": 56, "range": [1, 128]})
    );
    let trim = |session: &mut EditorSession, end| {
        session.dispatch(EditorCommand::UpdatePlacementMove {
            revision: revision(session),
            start: None,
            index: None,
            end: Some(end),
            track: None,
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
            track: None,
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
        edge: None,
        track: None,
        mode: None,
    })?;
    assert_eq!(once["state"]["frame"], 20);
    let sound = session.dispatch(EditorCommand::MovePlacement {
        revision: revision(&session),
        occurrence: "A1:pings.wav@0".into(),
        start: None,
        index: None,
        end: Some(64),
        edge: None,
        track: None,
        mode: None,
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
        shorter(&original).replace("[0,96) A1 assets/pings.wav", "[0,64) A1 assets/pings.wav")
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
    let mut session = EditorSession::open(&project.path().join("composition.timeline"))?;
    session.dispatch(EditorCommand::MovePlacement {
        revision: 0,
        occurrence: "A1:pings.wav@128".into(),
        start: Some(120),
        index: None,
        end: None,
        edge: None,
        track: None,
        mode: None,
    })?;
    // The handle stops where the source ends, eight frames short of the picture.
    let began = session.dispatch(EditorCommand::BeginPlacementMove {
        revision: 1,
        occurrence: "A1:pings.wav@120".into(),
        edge: Some(Edge::End),
        mode: None,
    })?;
    assert_eq!(began["placementMove"]["range"], json!([121, 184]));
    session.dispatch(EditorCommand::CancelPlacementMove { revision: 1 })?;
    let overrun = session.dispatch(EditorCommand::MovePlacement {
        revision: 1,
        occurrence: "A1:pings.wav@120".into(),
        start: None,
        index: None,
        end: Some(192),
        edge: None,
        track: None,
        mode: None,
    });
    let overrun = overrun.unwrap_err();
    assert!(overrun.message.contains("audio trim exceeds"), "{overrun}");
    assert_eq!(revision(&session), 1);
    Ok(())
}

fn frame(session: &mut EditorSession, frame: u32) -> Result<Arc<Vec<u8>>> {
    let revision = session.state().revision;
    Ok(session.render(revision, frame)?.rgba)
}

#[test]
fn a_front_trim_keeps_what_remains_on_its_film_frames() -> Result<()> {
    let (project, original) = atlas(str::to_owned)?;
    let index = project.path().join("composition.timeline");
    let mut session = EditorSession::open(&index)?;
    let before = pictures(&mut session)?;
    let began = session.dispatch(EditorCommand::BeginPlacementMove {
        revision: 0,
        occurrence: "V2:transmission@0".into(),
        edge: Some(Edge::Start),
        mode: None,
    })?;
    // The badge has nothing before its first frame, so its start only moves later.
    assert_eq!(
        began["placementMove"],
        json!({"kind": "trim", "edge": "start", "occurrence": "V2:transmission@0", "track": "V2", "from": 0, "range": [0, 55]})
    );
    let trimmed = session.dispatch(EditorCommand::UpdatePlacementMove {
        revision: 0,
        start: Some(8),
        index: None,
        end: None,
        track: None,
    })?;
    // The picture parks on the first frame the badge keeps.
    assert_eq!(trimmed["state"]["frame"], 8);
    assert_eq!(
        trimmed["state"]["placementMove"]["occurrence"],
        "V2:transmission@8"
    );
    assert_eq!(
        trimmed["change"]["damage"],
        json!({"picture": {"kind": "ranges", "ranges": [[0, 56]]}, "audio": {"kind": "none"}})
    );
    assert_eq!(
        trimmed["change"]["timeline"],
        json!({"kind": "known",
            "occurrences": [{"path": "V2:transmission@8", "ranges": [[8, 56]]}],
            "thumbnails": [{"path": "V2:transmission@8", "ranges": [[8, 56]]}]})
    );
    session.dispatch(EditorCommand::FinishPlacementMove { revision: 1 })?;
    // Frame 4 lost the badge. Frame 42 shows it exactly as before: it did not slide.
    let after = pictures(&mut session)?;
    assert!(after[0] != before[0]);
    assert!(after[1..] == before[1..]);
    session.dispatch(EditorCommand::Save { revision: 1 })?;
    assert_eq!(
        fs::read_to_string(&index)?,
        original.replace(
            "[0,56) V2 transmission\n[0,96) A1 assets/pings.wav  # opening cue\n",
            "[0,96) A1 assets/pings.wav  # opening cue\n[8,56) V2 transmission in 8\n"
        )
    );
    // Back out to where it began: one undo step for the drag.
    let undone = session.dispatch(EditorCommand::Undo { revision: 1 })?;
    assert_eq!(undone["state"]["canUndo"], false);
    assert!(pictures(&mut session)? == before);
    Ok(())
}

#[test]
fn a_roll_moves_one_cut_and_a_shot_trims_into_a_gap() -> Result<()> {
    let (project, original) = atlas(str::to_owned)?;
    let index = project.path().join("composition.timeline");
    let mut session = EditorSession::open(&index)?;
    let before = pictures(&mut session)?;
    let (was_66, was_150) = (frame(&mut session, 66)?, frame(&mut session, 150)?);

    // The cut at 64, held by the start of the analysis. It is the same cut as
    // the end of the survey, and it moves six frames later.
    let began = session.dispatch(EditorCommand::BeginPlacementMove {
        revision: 0,
        occurrence: "V1:analysis@64".into(),
        edge: Some(Edge::Start),
        mode: Some(TrimMode::Roll),
    })?;
    assert_eq!(
        began["placementMove"],
        json!({"kind": "roll", "edge": "start", "occurrence": "V1:analysis@64", "track": "V1", "from": 64, "range": [64, 127]})
    );
    let rolled = session.dispatch(EditorCommand::UpdatePlacementMove {
        revision: 0,
        start: Some(70),
        index: None,
        end: None,
        track: None,
    })?;
    assert_eq!(rolled["state"]["frame"], 70);
    assert_eq!(
        rolled["state"]["placementMove"]["occurrence"],
        "V1:analysis@70"
    );
    assert_eq!(rolled["change"]["timeline"]["kind"], "known");
    assert_eq!(
        rolled["change"]["damage"]["picture"],
        json!({"kind": "ranges", "ranges": [[0, 128]]})
    );
    session.dispatch(EditorCommand::FinishPlacementMove { revision: 1 })?;
    // Only the six frames between the old cut and the new one show another picture.
    assert!(pictures(&mut session)? == before);
    assert!(frame(&mut session, 66)? != was_66);

    // The last shot has nothing after it. Its end trims into a gap, which is black.
    let ended = session.dispatch(EditorCommand::MovePlacement {
        revision: 1,
        occurrence: "V1:survey@128".into(),
        start: None,
        index: None,
        end: Some(140),
        edge: None,
        track: None,
        mode: None,
    })?;
    assert_eq!(ended["state"]["revision"], 2);
    assert!(frame(&mut session, 150)? != was_150);
    assert!(frame(&mut session, 100)? == before[4]);
    session.dispatch(EditorCommand::Save { revision: 2 })?;
    let saved = fs::read_to_string(&index)?;
    assert!(saved.contains("[0,70) V1 survey\n"), "{saved}");
    assert!(saved.contains("[70,128) V1 analysis in 6\n"), "{saved}");
    assert!(
        saved.contains("[128,140) V1 survey\n  [0,12) CAM wide\n"),
        "{saved}"
    );
    assert!(!saved.contains("CAM detail"), "{saved}");
    // The film is as long as before: the badge and the cue still run to 192.
    assert_eq!(session.inspection().duration, 192);

    for revision in [2, 3] {
        session.dispatch(EditorCommand::Undo { revision })?;
    }
    session.dispatch(EditorCommand::Save { revision: 4 })?;
    assert_eq!(fs::read_to_string(&index)?, original);
    Ok(())
}

#[test]
fn one_edge_takes_a_plain_trim_a_ripple_or_a_roll_as_the_host_asks() -> Result<()> {
    let (project, original) = atlas(str::to_owned)?;
    let index = project.path().join("composition.timeline");
    let mut session = EditorSession::open(&index)?;
    let before = pictures(&mut session)?;
    let begin = |session: &mut EditorSession, mode| {
        session.dispatch(EditorCommand::BeginPlacementMove {
            revision: revision(session),
            occurrence: "V1:survey@0".into(),
            edge: Some(Edge::End),
            mode,
        })
    };
    let to = |session: &mut EditorSession, end| {
        session.dispatch(EditorCommand::UpdatePlacementMove {
            revision: revision(session),
            start: None,
            index: None,
            end: Some(end),
            track: None,
        })
    };
    let cancel = |session: &mut EditorSession| {
        session.dispatch(EditorCommand::CancelPlacementMove {
            revision: revision(session),
        })
    };

    // A plain trim: only this edge moves. It stops at the next shot, and eight
    // frames shorter it leaves eight black frames. Nothing after the gap moves.
    let plain = begin(&mut session, None)?;
    assert_eq!(
        plain["placementMove"],
        json!({"kind": "trim", "edge": "end", "occurrence": "V1:survey@0", "track": "V1", "from": 64, "range": [1, 64]})
    );
    to(&mut session, 56)?;
    assert!(frame(&mut session, 60)? != before[2]);
    assert!(pictures(&mut session)?[3..] == before[3..]);
    assert_eq!(session.inspection().duration, 192);
    let over = to(&mut session, 70).unwrap_err();
    assert!(over.message.contains("overlapping V1"), "{over}");
    cancel(&mut session)?;

    // A ripple: the film after the shot comes eight frames earlier, with the
    // overlay and the sound that start there. Each later picture is the same
    // picture eight frames sooner, and the film is eight frames shorter.
    let ripple = begin(&mut session, Some(TrimMode::Ripple))?;
    assert_eq!(
        ripple["placementMove"],
        json!({"kind": "ripple", "edge": "end", "occurrence": "V1:survey@0", "track": "V1", "from": 64, "range": [1, 192]})
    );
    let rippled = to(&mut session, 56)?;
    assert_eq!(rippled["state"]["frame"], 55);
    assert_eq!(rippled["change"]["timeline"]["kind"], "known");
    assert_eq!(session.inspection().duration, 184);
    for (now, was) in [(78, 3), (92, 4), (132, 5)] {
        assert!(frame(&mut session, now)? == before[was], "frame {now}");
    }
    session.dispatch(EditorCommand::FinishPlacementMove {
        revision: revision(&session),
    })?;
    session.dispatch(EditorCommand::Save {
        revision: revision(&session),
    })?;
    let saved = fs::read_to_string(&index)?;
    assert!(
        saved.contains("[0,56) V1 survey\n[0,56) V2 transmission\n"),
        "{saved}"
    );
    assert!(
        saved.contains("[56,120) V1 analysis\n[120,184) V1 survey\n"),
        "{saved}"
    );
    assert!(
        saved.contains("[120,184) V2 transmission\n[120,184) A1 assets/pings.wav in 128\n"),
        "{saved}"
    );
    // One undo returns the whole ripple.
    session.dispatch(EditorCommand::Undo {
        revision: revision(&session),
    })?;
    assert!(pictures(&mut session)? == before);
    session.dispatch(EditorCommand::Save {
        revision: revision(&session),
    })?;
    assert_eq!(fs::read_to_string(&index)?, original);

    // A ripple at the head of a shot, as one step: the shot keeps its first film
    // frame, shows itself from ten frames in, and the film after it closes up.
    let head = session.dispatch(EditorCommand::MovePlacement {
        revision: revision(&session),
        occurrence: "V1:analysis@64".into(),
        start: Some(74),
        index: None,
        end: None,
        edge: Some(Edge::Start),
        mode: Some(TrimMode::Ripple),
        track: None,
    })?;
    assert_eq!(head["state"]["dirty"], false);
    assert!(
        frame(&mut session, 76)? == before[3],
        "analysis frame 22 plays ten frames sooner"
    );
    assert!(frame(&mut session, 130)? == before[5]);

    // Only shots ripple or roll, and a roll needs a shot on the other side of the edge.
    for (occurrence, edge, mode) in [
        ("V2:transmission@0", Edge::End, TrimMode::Ripple),
        ("V2:transmission@0", Edge::Start, TrimMode::Roll),
        ("V1:survey@0", Edge::Start, TrimMode::Roll),
    ] {
        let refused = session
            .dispatch(EditorCommand::BeginPlacementMove {
                revision: revision(&session),
                occurrence: occurrence.into(),
                edge: Some(edge),
                mode: Some(mode),
            })
            .unwrap_err();
        assert_eq!(refused.code, "unsupportedPlacement", "{occurrence}");
    }
    Ok(())
}
