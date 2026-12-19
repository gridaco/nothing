#![cfg(all(feature = "host-audio", unix))]

use anyhow::Result;
use nothing_engine::editor::{EditorCommand, EditorSession};
use serde_json::json;
use std::fs;

#[path = "support/editor_timeline.rs"]
mod editor_timeline;

#[test]
fn timeline_names_are_editable_in_a_working_draft_and_undoable() -> Result<()> {
    let temp = tempfile::tempdir()?;
    editor_timeline::write(temp.path(), editor_timeline::MASTER)?;
    let mut session =
        EditorSession::open_saving(temp.path(), nothing_engine::editor::Saving::Manual)?;
    let original_name = session.dispatch(EditorCommand::Inspect)?["name"].clone();
    session.dispatch(EditorCommand::SetTrackEnabled {
        revision: 0,
        scope: "root".into(),
        track: "V2".into(),
        enabled: false,
    })?;
    let rename = session.dispatch(EditorCommand::RenameTimeline {
        revision: 1,
        scope: None,
        name: "Second Cut".into(),
    })?;
    assert_eq!(
        rename["change"]["damage"],
        json!({"picture":{"kind":"none"}, "audio":{"kind":"none"}})
    );
    assert_eq!(
        session.dispatch(EditorCommand::Inspect)?["name"],
        "Second Cut"
    );
    session.dispatch(EditorCommand::Undo { revision: 2 })?;
    assert_eq!(
        session.dispatch(EditorCommand::Inspect)?["name"],
        original_name
    );
    assert!(session.state().dirty && session.state().can_undo);
    assert!(
        !session
            .state()
            .tracks
            .iter()
            .find(|track| track.track == "V2")
            .unwrap()
            .enabled
    );
    session.dispatch(EditorCommand::Undo { revision: 3 })?;
    assert!(!session.state().dirty);
    session.dispatch(EditorCommand::RenameTimeline {
        revision: 4,
        scope: Some("V1:analysis@64".into()),
        name: "The Deep".into(),
    })?;
    assert_eq!(
        session.dispatch(EditorCommand::Inspect)?["name"],
        original_name
    );
    session.dispatch(EditorCommand::Save { revision: 5 })?;
    let nested = temp.path().join("analysis");
    let name = nothing_engine::read_timeline_name(&nested)?;
    assert_eq!(name.as_deref(), Some("The Deep"));
    Ok(())
}

#[test]
fn public_root_overlay_edit_preserves_nested_artwork_and_round_trips() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let master = temp.path().join("composition.timeline");
    editor_timeline::write(temp.path(), editor_timeline::MASTER)?;
    let original = fs::read_to_string(&master)?;
    let mut session = EditorSession::open(&master)?;
    session.dispatch(EditorCommand::Seek { frame: 42 })?;
    let opening = session.render(0, 42)?;
    let gap = session.render(0, 86)?;
    let reprise = session.render(0, 140)?;

    let edit = session.dispatch(EditorCommand::SetTrackEnabled {
        revision: 0,
        scope: "root".into(),
        track: "V2".into(),
        enabled: false,
    })?;
    assert_eq!(
        edit["change"]["damage"],
        json!({"picture": {"kind": "ranges", "ranges": [[0,56],[128,192]]}, "audio": {"kind": "none"}})
    );
    let edited = session.render(1, 42)?;
    assert_ne!(edited.rgba, opening.rgba);
    assert_eq!(session.render(1, 86)?.rgba, gap.rgba);
    assert_ne!(session.render(1, 140)?.rgba, reprise.rgba);
    // The switch is in the index as soon as it is made.
    assert_ne!(fs::read_to_string(&master)?, original);

    session.dispatch(EditorCommand::Undo { revision: 1 })?;
    assert_eq!(session.render(2, 42)?.rgba, opening.rgba);
    session.dispatch(EditorCommand::Redo { revision: 2 })?;
    assert_eq!(session.render(3, 42)?.rgba, edited.rgba);
    session.dispatch(EditorCommand::Save { revision: 3 })?;
    let (header, body) = original.split_once('\n').unwrap();
    assert_eq!(
        fs::read_to_string(&master)?,
        format!("{header}\ntrack V2 off\n{body}")
    );

    drop(session);
    let mut reopened = EditorSession::open(&master)?;
    let state = reopened.state();
    let lane = state.tracks.iter().find(|lane| lane.track == "V2").unwrap();
    assert!(!lane.enabled);
    assert!(!state.dirty && !state.can_undo);
    assert_eq!(reopened.render(0, 42)?.rgba, edited.rgba);
    assert_eq!(reopened.render(0, 86)?.rgba, gap.rgba);

    // Every overlay and sound track has a switch. The picture track has none.
    let switches: Vec<_> = state
        .tracks
        .iter()
        .map(|lane| (lane.track.as_str(), lane.editable))
        .collect();
    assert_eq!(switches, [("A1", true), ("V1", false), ("V2", true)]);
    let muted = reopened.dispatch(EditorCommand::SetTrackEnabled {
        revision: 0,
        scope: "root".into(),
        track: "A1".into(),
        enabled: false,
    })?;
    assert_eq!(
        muted["change"]["damage"],
        json!({"picture": {"kind": "none"}, "audio": {"kind": "all"}})
    );
    let inspection = reopened.dispatch(EditorCommand::Inspect)?;
    let sounds: Vec<_> = inspection["placements"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|placement| placement["track"] == "A1")
        .map(|placement| placement["enabled"].clone())
        .collect();
    assert_eq!(sounds, [json!(false), json!(false)]);
    reopened.dispatch(EditorCommand::Save { revision: 1 })?;
    assert_eq!(
        fs::read_to_string(&master)?,
        format!("{header}\ntrack V2 off\ntrack A1 off\n{body}")
    );
    let refused = reopened
        .dispatch(EditorCommand::SetTrackEnabled {
            revision: 1,
            scope: "root".into(),
            track: "V1".into(),
            enabled: false,
        })
        .unwrap_err();
    assert_eq!(refused.code, "unsupportedTrack");
    Ok(())
}
