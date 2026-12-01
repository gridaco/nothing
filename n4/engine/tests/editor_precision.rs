#![cfg(feature = "host-audio")]
//! Scene-relative alignment and spacing through the headless editor commands.

use anyhow::{Context, Result};
use n4_engine::editor::{
    EditorCommand, EditorSession, LayerRef, Saving, Target, ViewportInput, hud::HudImage,
};
use serde_json::Value;
use std::fs;

const ALIGNMENT_INK: [u8; 4] = [239, 68, 68, 255];

fn selection() -> Result<(tempfile::TempDir, EditorSession)> {
    let folder = tempfile::tempdir()?;
    fs::write(
        folder.path().join("composition.timeline"),
        "composition fps 24/1 size 384x216\n[0,24) V1 card\n",
    )?;
    fs::write(
        folder.path().join("card.xml"),
        r##"<sequence background="#203040">
  <rect name="Moving" position="40 27" width="50" height="40" fill="#ffeeaa"/>
  <rect name="Neighbor" position="225 110" width="48" height="32" fill="#aabbff"/>
</sequence>
"##,
    )?;
    let mut session = EditorSession::open_saving(folder.path(), Saving::Manual)?;
    session.dispatch(EditorCommand::Select {
        revision: session.state().revision,
        target: Some(Target::Layer { layer: layer(0) }),
        targets: None,
    })?;
    Ok((folder, session))
}

fn layer(index: usize) -> LayerRef {
    LayerRef {
        occurrence: "V1:card@0".into(),
        layers: vec![index],
    }
}

fn geometry(session: &mut EditorSession, index: usize) -> Result<Value> {
    Ok(session.dispatch(EditorCommand::LayerGeometry {
        revision: session.state().revision,
        frame: 0,
        layer: layer(index),
    })?)
}

fn quad(session: &mut EditorSession) -> Result<[[f64; 2]; 4]> {
    Ok(serde_json::from_value(
        geometry(session, 0)?["compositionQuad"].clone(),
    )?)
}

fn neighbor_left(session: &mut EditorSession) -> Result<f64> {
    let points: Vec<[f64; 2]> =
        serde_json::from_value(geometry(session, 1)?["outline"]["showing"].clone())?;
    points
        .iter()
        .map(|point| point[0])
        .reduce(f64::min)
        .context("the neighbor has no visible edge")
}

fn viewport(session: &mut EditorSession, input: ViewportInput) -> Result<Value> {
    Ok(session.dispatch(EditorCommand::ViewportInput {
        revision: session.state().revision,
        frame: 0,
        input,
    })?)
}

fn press(session: &mut EditorSession, point: [f64; 2]) -> Result<Value> {
    viewport(
        session,
        ViewportInput::Down {
            pointer: 1,
            point,
            pixel: 1.,
            time: 100.,
            shift: false,
            deep: false,
            alt: false,
            skip_text_edit: false,
        },
    )
}

fn pixel(tile: &HudImage, x: u32, y: u32) -> [u8; 4] {
    if x < tile.origin[0]
        || y < tile.origin[1]
        || x >= tile.origin[0] + tile.size[0]
        || y >= tile.origin[1] + tile.size[1]
    {
        return [0; 4];
    }
    let offset = 4 * ((y - tile.origin[1]) * tile.size[0] + x - tile.origin[0]) as usize;
    tile.rgba[offset..offset + 4].try_into().unwrap()
}

fn assert_only_selection_history(session: &mut EditorSession) -> Result<()> {
    assert!(session.state().can_undo);
    let revision = session.state().revision;
    let undone = session.dispatch(EditorCommand::Undo { revision })?;
    assert_eq!(undone["change"], Value::Null);
    let state = session.state();
    assert_eq!(state.revision, revision);
    assert!(state.selections.is_empty());
    assert!(!state.can_undo);
    Ok(())
}

#[test]
fn moving_aligns_to_the_neighbor_and_undo_restores_the_original_pose() -> Result<()> {
    let (_folder, mut session) = selection()?;
    let original = quad(&mut session)?;
    let target = neighbor_left(&mut session)?;
    let start = [65., 47.];
    press(&mut session, start)?;
    let travel = target - original[1][0] - 2.;
    let point = [start[0] + travel, start[1]];
    let step = viewport(
        &mut session,
        ViewportInput::Move {
            pointer: 1,
            point,
            travel,
            shift: true,
            alt: false,
            samples: Vec::new(),
        },
    )?;
    assert_eq!(step["state"]["transform"]["hasSnapGuides"], true);
    assert!((quad(&mut session)?[1][0] - target).abs() < 0.02);
    let hud = session
        .render_hud(0, None)?
        .context("no aligned selection HUD")?;
    assert_eq!(pixel(&hud, target.round() as u32, 90), ALIGNMENT_INK);
    let guide_x = target.round() as u32;
    assert!(
        pixel(&hud, guide_x + 1, 48)[3] > 0,
        "moving edge midpoint has a crosshair"
    );
    assert!(
        pixel(&hud, guide_x - 1, 125)[3] > 0,
        "neighbor edge midpoint has a crosshair"
    );
    assert_eq!(pixel(&hud, guide_x + 1, 90), [0; 4]);

    let done = viewport(
        &mut session,
        ViewportInput::Up {
            pointer: 1,
            point,
            travel,
            time: 150.,
            shift: true,
            alt: false,
            samples: Vec::new(),
        },
    )?;
    assert!(done["state"]["transform"].is_null());
    let hud = session
        .render_hud(0, None)?
        .context("no parked selection HUD")?;
    assert_ne!(pixel(&hud, target.round() as u32, 90), ALIGNMENT_INK);
    session.dispatch(EditorCommand::Undo {
        revision: session.state().revision,
    })?;
    assert_eq!(quad(&mut session)?, original);
    assert_only_selection_history(&mut session)?;
    Ok(())
}

#[test]
fn resizing_a_side_aligns_the_held_edge_and_keeps_the_opposite_edge() -> Result<()> {
    let (_folder, mut session) = selection()?;
    let original = quad(&mut session)?;
    let target = neighbor_left(&mut session)?;
    let start = [original[1][0], 47.];
    let down = press(&mut session, start)?;
    assert_eq!(
        down["state"]["transform"]["edge"],
        serde_json::json!([1, 0])
    );
    let travel = target - start[0] - 3.;
    let step = viewport(
        &mut session,
        ViewportInput::Move {
            pointer: 1,
            point: [start[0] + travel, start[1]],
            travel,
            shift: false,
            alt: false,
            samples: Vec::new(),
        },
    )?;
    assert_eq!(step["state"]["transform"]["hasSnapGuides"], true);
    let resized = quad(&mut session)?;
    assert!(
        (resized[1][0] - target).abs() < 0.03,
        "right edge: {resized:?}"
    );
    assert!(
        (resized[0][0] - original[0][0]).abs() < 0.03,
        "left edge: {resized:?}"
    );
    assert_eq!(
        resized.map(|point| point[1]),
        original.map(|point| point[1])
    );
    let hud = session
        .render_hud(0, None)?
        .context("no aligned resize HUD")?;
    assert_eq!(pixel(&hud, target.round() as u32, 90), ALIGNMENT_INK);
    viewport(&mut session, ViewportInput::Cancel { pointer: 1 })?;
    assert_eq!(quad(&mut session)?, original);
    assert_eq!(session.state().revision, 0);
    assert_only_selection_history(&mut session)?;
    Ok(())
}

#[test]
fn an_unrepresentable_release_does_not_commit_the_previous_preview() -> Result<()> {
    let (folder, mut session) = selection()?;
    let original = quad(&mut session)?;
    let path = folder.path().join("card.xml");
    let source = fs::read_to_string(&path)?;
    press(&mut session, [65., 47.])?;
    viewport(
        &mut session,
        ViewportInput::Move {
            pointer: 1,
            point: [80., 47.],
            travel: 15.,
            shift: true,
            alt: false,
            samples: Vec::new(),
        },
    )?;
    assert_ne!(quad(&mut session)?, original);
    let rejected = viewport(
        &mut session,
        ViewportInput::Up {
            pointer: 1,
            point: [1e16, 47.],
            travel: 1e16,
            time: 150.,
            shift: true,
            alt: false,
            samples: Vec::new(),
        },
    );
    assert!(rejected.is_err());
    let state = session.state();
    assert_eq!(state.revision, 0);
    assert!(state.transform.is_none());
    assert_eq!(quad(&mut session)?, original);
    assert_eq!(fs::read_to_string(&path)?, source);
    assert_only_selection_history(&mut session)?;
    Ok(())
}

#[test]
fn option_hover_changes_the_hud_only_and_measures_to_a_layer_or_frame() -> Result<()> {
    let (_folder, mut session) = selection()?;
    let original = quad(&mut session)?;
    let middle = original[0][1].midpoint(original[3][1]).round() as u32;
    let hover = |session: &mut EditorSession, point, alt| {
        viewport(
            session,
            ViewportInput::Hover {
                point,
                pixel: 1.,
                deep: false,
                alt,
            },
        )
    };
    let hud = |session: &EditorSession| -> Result<HudImage> {
        session.render_hud(0, None)?.context("no selection HUD")
    };
    let neighbor = [249., 126.];
    hover(&mut session, neighbor, false)?;
    assert_ne!(pixel(&hud(&session)?, 150, middle), ALIGNMENT_INK);
    let parked = session.state();
    hover(&mut session, neighbor, true)?;
    assert_eq!(session.state().revision, parked.revision);
    assert!(session.hud_version() > parked.hud_version);
    assert_eq!(pixel(&hud(&session)?, 150, middle), ALIGNMENT_INK);
    let measured = session.hud_version();
    hover(&mut session, neighbor, false)?;
    assert!(session.hud_version() > measured);
    assert_ne!(pixel(&hud(&session)?, 150, middle), ALIGNMENT_INK);

    hover(&mut session, [350., 200.], true)?;
    assert_eq!(pixel(&hud(&session)?, 15, middle), ALIGNMENT_INK);
    viewport(&mut session, ViewportInput::Leave)?;
    assert_ne!(pixel(&hud(&session)?, 15, middle), ALIGNMENT_INK);
    assert_eq!(session.state().revision, parked.revision);
    assert_eq!(quad(&mut session)?, original);
    assert_only_selection_history(&mut session)?;
    Ok(())
}
