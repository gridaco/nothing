#![cfg(feature = "host-audio")]
//! Shared viewport edits across authored files, with one reversible transaction.

use anyhow::{Context, Result};
use n4_engine::editor::{EditorCommand, EditorSession};
use serde_json::{Value, json};
use std::fs;

const INDEX: &str = "composition fps 24/1 size 320x220\n[0,24) V1 plate\n[0,24) V2 badge\n";
const PLATE: &str = r##"<sequence background="#102030">
  <!-- The plate uses a stretched parent. -->
  <g position="30 24" scale="2 1">
    <rect position="10 10" width="26" height="18" fill="#ffba64"/>
  </g>
</sequence>
"##;
const BADGE: &str = r##"<sequence>
  <!-- The badge uses a turned parent. -->
  <g position="236 90" rotation="90" scale="1 2">
    <rect position="10 12" width="20" height="17" fill="#ffffff"/>
  </g>
</sequence>
"##;
const MEMBERS: [&str; 2] = ["V1:plate@0", "V2:badge@0"];
const IDENTITY: [[f64; 3]; 2] = [[1., 0., 0.], [0., 1., 0.]];

struct Film {
    folder: tempfile::TempDir,
    session: EditorSession,
}

impl Film {
    fn open(index: &str) -> Result<Self> {
        let folder = tempfile::tempdir()?;
        fs::write(folder.path().join("composition.timeline"), index)?;
        fs::write(folder.path().join("plate.xml"), PLATE)?;
        fs::write(folder.path().join("badge.xml"), BADGE)?;
        let session = EditorSession::open(folder.path())?;
        Ok(Self { folder, session })
    }

    fn ask(&mut self, mut request: Value) -> Result<Value> {
        request["revision"] = self.session.state().revision.into();
        Ok(self.session.dispatch(serde_json::from_value(request)?)?)
    }

    fn select(&mut self, members: [&str; 2]) -> Result<()> {
        let targets = members
            .map(|occurrence| json!({"kind":"layer", "occurrence":occurrence, "layers":[0,0]}));
        let state = self.ask(json!({"op":"select", "targets":targets}))?;
        assert_eq!(state["selections"], json!(targets));
        Ok(())
    }

    fn samples(&mut self) -> Result<[Sample; 2]> {
        let mut sample = |occurrence| -> Result<Sample> {
            let geometry = self.ask(json!({
                "op":"layerGeometry", "frame":0, "layer":{"occurrence":occurrence, "layers":[0,0]},
            }))?;
            Ok(Sample {
                rows: serde_json::from_value(geometry["localToComposition"].clone())?,
                quad: serde_json::from_value(geometry["compositionQuad"].clone())?,
            })
        };
        Ok([sample(MEMBERS[0])?, sample(MEMBERS[1])?])
    }

    fn begin(&mut self, point: [f64; 2], kind: &str) -> Result<Value> {
        let reply =
            self.ask(json!({"op":"beginTransform", "frame":0, "point":point, "pixel":1}))?;
        assert_eq!(reply["transform"]["kind"], kind, "{reply}");
        let layers = MEMBERS.map(|occurrence| json!({"occurrence":occurrence, "layers":[0,0]}));
        assert_eq!(reply["transform"]["layers"], json!(layers));
        Ok(reply)
    }

    fn update(&mut self, point: [f64; 2]) -> Result<Value> {
        self.ask(json!({"op":"updateTransform", "point":point}))
    }

    fn files(&self) -> Result<[String; 2]> {
        Ok([
            fs::read_to_string(self.folder.path().join("plate.xml"))?,
            fs::read_to_string(self.folder.path().join("badge.xml"))?,
        ])
    }

    fn undo_selection(&mut self) -> Result<()> {
        assert!(self.session.state().can_undo);
        let revision = self.session.state().revision;
        let undone = self.ask(json!({"op":"undo"}))?;
        assert_eq!(undone["state"]["revision"], revision);
        assert_eq!(undone["change"], Value::Null);
        assert!(self.session.state().selections.is_empty());
        assert!(!self.session.state().can_undo);
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Sample {
    rows: [[f64; 3]; 2],
    quad: [[f64; 2]; 4],
}

fn envelope(samples: [Sample; 2]) -> [[f64; 2]; 2] {
    let mut low = [f64::INFINITY; 2];
    let mut high = [f64::NEG_INFINITY; 2];
    for point in samples.into_iter().flat_map(|sample| sample.quad) {
        for axis in 0..2 {
            low[axis] = low[axis].min(point[axis]);
            high[axis] = high[axis].max(point[axis]);
        }
    }
    [low, high]
}

fn center([low, high]: [[f64; 2]; 2]) -> [f64; 2] {
    [low[0].midpoint(high[0]), low[1].midpoint(high[1])]
}

fn translated([x, y]: [f64; 2]) -> [[f64; 3]; 2] {
    [[1., 0., x], [0., 1., y]]
}

#[track_caller]
fn transformed(before: [Sample; 2], after: [Sample; 2], edit: [[f64; 3]; 2]) {
    for (original, next) in before.into_iter().zip(after) {
        let expected = edit.map(|[a, b, origin]| {
            let [u, v] = original.rows;
            [
                a * u[0] + b * v[0],
                a * u[1] + b * v[1],
                a * u[2] + b * v[2] + origin,
            ]
        });
        for (got, want) in next.rows.iter().flatten().zip(expected.iter().flatten()) {
            // Position writeback rounds in each member's own coordinates.
            assert!(
                (got - want).abs() < 0.025,
                "{:?} != {expected:?}",
                next.rows
            );
        }
    }
}

#[test]
fn the_shared_body_moves_from_the_gap_and_snaps_to_the_frame_as_one_edit() -> Result<()> {
    let mut film = Film::open(INDEX)?;
    film.select(MEMBERS)?;
    let before = film.samples()?;
    let midpoint = center(envelope(before));
    let gap = film.ask(json!({"op":"hitTest", "frame":0, "point":midpoint}))?;
    assert_eq!(gap["hits"], json!([]));
    let point = [157., midpoint[1]];
    let travel = (point[0] - midpoint[0]).abs();
    film.ask(json!({
        "op":"viewportInput", "frame":0, "phase":"down", "pointer":7,
        "point":midpoint, "pixel":1, "time":100,
    }))?;
    let step = film.ask(json!({
        "op":"viewportInput", "frame":0, "phase":"move", "pointer":7,
        "point":point, "travel":travel, "shift":true,
    }))?;
    assert_eq!(step["state"]["transform"]["hasSnapGuides"], true, "{step}");
    transformed(
        before,
        film.samples()?,
        translated([160. - midpoint[0], 0.]),
    );

    let tile = film
        .session
        .render_hud(0, None)?
        .context("no alignment HUD")?;
    assert!(tile.origin[0] <= 160 && tile.origin[1] <= 5);
    let index = (((5 - tile.origin[1]) * tile.size[0] + 160 - tile.origin[0]) * 4) as usize;
    assert_eq!(&tile.rgba[index..index + 4], [239, 68, 68, 255]);

    let done = film.ask(json!({
        "op":"viewportInput", "frame":0, "phase":"up", "pointer":7,
        "point":point, "travel":travel, "time":130, "shift":true,
    }))?;
    assert!(done["state"]["transform"].is_null());
    let after = film.files()?;
    assert_ne!(after[0], PLATE);
    assert_ne!(after[1], BADGE);
    film.ask(json!({"op":"undo"}))?;
    assert_eq!(film.files()?, [PLATE, BADGE]);
    film.undo_selection()?;
    film.ask(json!({"op":"redo"}))?;
    film.ask(json!({"op":"redo"}))?;
    assert_eq!(film.files()?, after);
    Ok(())
}

#[test]
fn shared_resize_and_rotation_keep_one_picture_anchor_across_parents() -> Result<()> {
    let mut film = Film::open(INDEX)?;
    film.select(MEMBERS)?;
    let initial = film.samples()?;
    let [low, high] = envelope(initial);
    film.begin(high, "scale")?;
    let [x, y] = low;
    let [u, v] = [1.25, 0.75];
    film.update([x + (high[0] - x) * u, y + (high[1] - y) * v])?;
    transformed(
        initial,
        film.samples()?,
        [[u, 0., x * (1. - u)], [0., v, y * (1. - v)]],
    );
    film.ask(json!({"op":"finishTransform"}))?;
    film.ask(json!({"op":"undo"}))?;
    assert_eq!(film.files()?, [PLATE, BADGE]);

    let [x, y] = center([low, high]);
    let from = [high[0] + 10., high[1] + 10.];
    let held = film.begin(from, "rotate")?;
    let pivot: [f64; 2] = serde_json::from_value(held["transform"]["center"].clone())?;
    assert_eq!(pivot, [x, y]);
    film.update([x - (from[1] - y), y + (from[0] - x)])?;
    transformed(
        initial,
        film.samples()?,
        [[0., -1., x + y], [1., 0., y - x]],
    );
    film.ask(json!({"op":"cancelTransform"}))?;
    transformed(initial, film.samples()?, IDENTITY);
    assert_eq!(film.files()?, [PLATE, BADGE]);
    film.undo_selection()?;
    Ok(())
}

#[test]
fn option_resize_snaps_the_shared_edge_about_its_fixed_center() -> Result<()> {
    let mut film = Film::open(INDEX)?;
    film.select(MEMBERS)?;
    let before = film.samples()?;
    let [low, high] = envelope(before);
    let [x, y] = center([low, high]);
    let start = [high[0], y];
    let stop = [163., y];
    let travel = (stop[0] - start[0]).abs();
    film.ask(json!({
        "op":"viewportInput", "frame":0, "phase":"down", "pointer":8,
        "point":start, "pixel":1, "time":100,
    }))?;
    let moved = film.ask(json!({
        "op":"viewportInput", "frame":0, "phase":"move", "pointer":8,
        "point":stop, "travel":travel, "alt":true,
    }))?;
    assert_eq!(moved["state"]["transform"]["kind"], "scale");
    assert_eq!(moved["state"]["transform"]["hasSnapGuides"], true);
    let factor = (160. - x) / (high[0] - x);
    transformed(
        before,
        film.samples()?,
        [[factor, 0., x * (1. - factor)], [0., 1., 0.]],
    );
    film.ask(json!({"op":"viewportInput", "frame":0, "phase":"cancel", "pointer":8}))?;
    assert_eq!(film.samples()?, before);
    assert_eq!(film.files()?, [PLATE, BADGE]);
    film.undo_selection()?;
    Ok(())
}

#[test]
fn nudging_a_shared_selection_moves_exactly_through_snap_reach() -> Result<()> {
    let mut film = Film::open(INDEX)?;
    film.select(MEMBERS)?;
    let before = film.samples()?;
    let initial_x = center(envelope(before))[0];
    film.ask(json!({"op":"nudgeSelection", "frame":0, "delta":[158. - initial_x, 0.]}))?;
    film.ask(json!({"op":"nudgeSelection", "frame":0, "delta":[1, 0]}))?;
    let after = film.samples()?;
    transformed(before, after, translated([159. - initial_x, 0.]));
    assert!((center(envelope(after))[0] - 159.).abs() < 0.025);
    film.ask(json!({"op":"undo"}))?;
    assert!((center(envelope(film.samples()?))[0] - 158.).abs() < 0.025);
    Ok(())
}

#[test]
fn aliased_occurrences_cannot_write_the_same_layer_twice() -> Result<()> {
    let index = format!("{INDEX}[0,24) V3 badge\n");
    let mut film = Film::open(&index)?;
    film.select(["V2:badge@0", "V3:badge@0"])?;
    let handle = film.ask(json!({"op":"handleAt", "frame":0, "point":[195,110], "pixel":1}))?;
    assert!(handle["handle"].is_null());
    let error = film
        .session
        .dispatch(EditorCommand::NudgeSelection {
            revision: film.session.state().revision,
            frame: 0,
            delta: [1., 0.],
        })
        .unwrap_err();
    assert_eq!(error.code, "notTransformable");
    assert_eq!(film.files()?, [PLATE, BADGE]);
    film.undo_selection()?;
    Ok(())
}

#[test]
fn editing_one_occurrence_previews_its_shared_artwork_in_all_visible_occurrences() -> Result<()> {
    let index = format!("{INDEX}[0,24) V3 badge\n");
    let mut film = Film::open(&index)?;
    film.ask(json!({
        "op":"select", "target":{"kind":"layer", "occurrence":"V2:badge@0", "layers":[0,0]}
    }))?;
    let revision = film.session.state().revision;
    let points = [[185, 110], [232, 110]];
    let baseline = film.ask(json!({"op":"render", "frame":0, "points":points}))?;
    let ground = json!([16, 32, 48, 255]);
    let ink = json!([255, 255, 255, 255]);
    assert_eq!(baseline["pixels"], json!([ink, ground]));
    let held =
        film.ask(json!({"op":"beginTransform", "frame":0, "point":[195, 110], "pixel":1}))?;
    assert_eq!(held["transform"]["layer"]["occurrence"], "V2:badge@0");
    let moved = film.update([225., 110.])?;
    let transform = &moved["state"]["transform"];
    let preview = film.ask(json!({
        "op":"transformPreview", "frame":0, "points":points,
        "gesture":transform["gesture"], "sequence":transform["sequence"]
    }))?;
    assert_eq!(preview["pixels"], json!([ground, ink]));
    assert_eq!(preview["trace"]["worker"], baseline["trace"]["worker"]);
    assert_eq!(film.session.state().revision, revision);
    assert_eq!(film.files()?, [PLATE, BADGE]);
    film.ask(json!({"op":"finishTransform"}))?;
    let accepted = film.ask(json!({"op":"render", "frame":0, "points":points}))?;
    assert_eq!(accepted["pixels"], preview["pixels"]);
    assert_eq!(accepted["trace"]["worker"], baseline["trace"]["worker"]);
    assert_eq!(film.session.state().revision, revision + 1);
    Ok(())
}

#[test]
fn an_external_reload_rebases_and_undoes_the_shared_edit_as_one_step() -> Result<()> {
    let mut film = Film::open(INDEX)?;
    film.select(MEMBERS)?;
    let initial = film.samples()?;
    let [x, y] = center(envelope(initial));
    film.begin([x, y], "move")?;
    let delta = [14., 18.];
    film.update([x + delta[0], y + delta[1]])?;
    let plate = PLATE.replace("The plate uses", "Outside edit to the plate uses");
    let badge = BADGE.replace("The badge uses", "Outside edit to the badge uses");
    fs::write(film.folder.path().join("plate.xml"), &plate)?;
    fs::write(film.folder.path().join("badge.xml"), &badge)?;

    let reloaded = film.ask(json!({"op":"reload", "discardChanges":false}))?;
    assert!(reloaded.get("notice").is_none(), "{reloaded}");
    assert!(reloaded["state"]["transform"].is_null());
    transformed(initial, film.samples()?, translated(delta));
    let done = film.files()?;
    for file in &done {
        assert!(file.contains("Outside edit"));
    }
    film.ask(json!({"op":"undo"}))?;
    assert_eq!(film.files()?, [plate, badge]);
    assert!(!film.session.state().can_undo);
    film.ask(json!({"op":"redo"}))?;
    assert_eq!(film.files()?, done);
    Ok(())
}

#[test]
fn an_external_reload_that_replaces_a_member_applies_none_of_the_shared_edit() -> Result<()> {
    let mut film = Film::open(INDEX)?;
    film.select(MEMBERS)?;
    let initial = film.samples()?;
    let [x, y] = center(envelope(initial));
    film.begin([x, y], "move")?;
    film.update([x + 14., y + 18.])?;
    let badge = BADGE.replace("<rect position", "<rect name=\"Replacement\" position");
    fs::write(film.folder.path().join("badge.xml"), &badge)?;

    let reloaded = film.ask(json!({"op":"reload"}))?;
    assert!(reloaded["state"]["transform"].is_null());
    assert!(
        reloaded["notice"]
            .as_str()
            .is_some_and(|notice| notice.contains("dropped"))
    );
    assert_eq!(film.samples()?, initial);
    assert_eq!(film.files()?, [PLATE, badge.as_str()]);
    film.undo_selection()?;
    Ok(())
}
