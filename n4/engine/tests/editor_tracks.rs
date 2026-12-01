#![cfg(all(feature = "host-audio", unix))]

use anyhow::Result;
use n4_engine::editor::{EditorCommand, EditorSession};
use serde_json::json;
use std::{fs, os::unix::fs::symlink, path::Path};

#[test]
fn public_root_overlay_edit_preserves_nested_artwork_and_round_trips() -> Result<()> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/signal-atlas");
    let temp = tempfile::tempdir()?;
    let master = temp.path().join("composition.timeline");
    fs::copy(source.join("composition.timeline"), &master)?;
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
