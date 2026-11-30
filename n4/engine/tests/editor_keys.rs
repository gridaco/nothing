#![cfg(feature = "host-audio")]
//! Keying a value: switching keys on, setting, moving and removing a key,
//! and choosing how a value leaves one.
//!
//! These tests ask through the editor's requests and never look at the text of
//! a file. The films they open are files under `tests/films`.

use anyhow::Result;
use n4_engine::editor::{EditorCommand, EditorSession};
use serde_json::{Value, json};
use std::{fs, path::Path};

const PLATE_COLOUR: [u8; 3] = [0xff, 0xba, 0x64];
const GROUND: [u8; 3] = [0x10, 0x20, 0x30];

struct Film {
    folder: tempfile::TempDir,
    session: EditorSession,
}

/// Copy a film of `tests/films` to a folder of its own and open it.
fn film(name: &str) -> Result<Film> {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let folder = tempfile::tempdir()?;
    for entry in fs::read_dir(here.join("tests/films").join(name))? {
        let entry = entry?;
        fs::copy(entry.path(), folder.path().join(entry.file_name()))?;
    }
    let session = EditorSession::open(folder.path())?;
    Ok(Film { folder, session })
}

/// The card starts at frame 12 of the film.
fn layer(layers: &[usize]) -> Value {
    json!({ "occurrence": "V1:card@12", "layers": layers })
}

const PLATE: &[usize] = &[0];
/// Inside a group that starts four frames into the card, so frame 0 of the
/// mark's clock is frame 16 of the film.
const MARK: &[usize] = &[1, 0];
const EVERY_LAYER: [&[usize]; 3] = [PLATE, &[1], MARK];
/// Frames of the film at which two films are compared.
const SAMPLES: [u32; 6] = [0, 14, 19, 24, 30, 45];

impl Film {
    fn revision(&self) -> u64 {
        self.session.state().revision
    }

    /// Send a request as a host writes it, with the current revision.
    fn ask(&mut self, mut request: Value) -> Result<Value, (String, String)> {
        request["revision"] = self.revision().into();
        let command: EditorCommand = serde_json::from_value(request).expect("a known request");
        self.session
            .dispatch(command)
            .map_err(|error| (error.code.to_owned(), error.message))
    }

    /// A request about one property of one layer.
    fn key(
        &mut self,
        op: &str,
        layers: &[usize],
        name: &str,
        more: Value,
    ) -> Result<Value, (String, String)> {
        let mut request = json!({ "op": op, "layer": layer(layers), "property": name });
        for (field, value) in more.as_object().unwrap() {
            request[field] = value.clone();
        }
        self.ask(request)
    }

    /// One property of a layer as the list gives it at `frame`.
    fn property(&mut self, layers: &[usize], name: &str, frame: u32) -> Value {
        let reply = self
            .ask(json!({ "op": "properties", "layer": layer(layers), "frame": frame }))
            .expect("the layer lists its properties");
        let found = reply["layers"][0]["properties"]
            .as_array()
            .unwrap()
            .iter()
            .find(|property| property["name"] == name);
        found.cloned().unwrap_or(Value::Null)
    }

    /// What every layer has at each sampled frame, which is the film as the
    /// model sees it over time.
    fn everything(&mut self) -> Vec<Value> {
        let mut all = Vec::new();
        for frame in SAMPLES {
            for layers in EVERY_LAYER {
                let request = json!({ "op": "properties", "layer": layer(layers), "frame": frame });
                all.push(self.ask(request).unwrap()["layers"][0].clone());
            }
        }
        all
    }

    fn colour(&mut self, frame: u32, x: usize, y: usize) -> Result<[u8; 3]> {
        let picture = self.session.render(self.revision(), frame)?;
        let at = (y * 320 + x) * 4;
        Ok([picture.rgba[at], picture.rgba[at + 1], picture.rgba[at + 2]])
    }

    fn undo_all(&mut self) -> usize {
        let mut steps = 0;
        while self.session.state().can_undo {
            self.ask(json!({ "op": "undo" })).unwrap();
            steps += 1;
        }
        steps
    }
}

fn frames(property: &Value) -> Vec<i64> {
    property["keys"]
        .as_array()
        .map(|keys| {
            keys.iter()
                .map(|key| key["frame"].as_i64().unwrap())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn a_keyed_value_lists_its_keys_on_the_frames_of_the_film() -> Result<()> {
    let mut film = film("keys")?;
    let reply = film
        .ask(json!({ "op": "properties", "layer": layer(MARK), "frame": 16 }))
        .unwrap();
    assert_eq!(reply["frame"], 16);
    assert_eq!(
        reply["easings"],
        json!(["linear", "hold", "ease-in", "ease-out", "ease-in-out"])
    );
    assert_eq!(
        film.property(MARK, "rotation", 16),
        json!({
            "name": "rotation", "group": "transform", "type": "number", "state": "keyed",
            "value": 0.0,
            "keys": [
                { "frame": 16, "value": 0.0, "easing": "linear" },
                { "frame": 28, "value": 90.0, "easing": "linear" },
            ],
            "default": 0.0, "unit": "deg", "keyable": true,
        })
    );
    // The value is the one at the frame asked for.
    assert_eq!(film.property(MARK, "rotation", 22)["value"], 45.0);
    assert_eq!(film.property(MARK, "rotation", 40)["value"], 90.0);
    // Where the layer does not show, it is the value nearest to that frame.
    assert_eq!(film.property(MARK, "rotation", 3)["value"], 0.0);
    assert_eq!(film.property(MARK, "rotation", 45)["value"], 90.0);
    // Without a frame, the playhead.
    film.ask(json!({ "op": "seek", "frame": 25 })).unwrap();
    let reply = film
        .ask(json!({ "op": "properties", "layer": layer(MARK) }))
        .unwrap();
    assert_eq!(reply["frame"], 25);
    // A value that is not keyed has no keys to list.
    assert_eq!(film.property(PLATE, "position", 16).get("keys"), None);
    assert_eq!(film.property(PLATE, "scale", 16)["keyable"], false);
    Ok(())
}

#[test]
fn keys_set_moved_and_eased_match_the_film_written_by_hand() -> Result<()> {
    let mut film = film("keys")?;
    let mut by_hand = self::film("keys-edited")?;
    let wanted = by_hand.everything();
    let before = film.everything();
    assert_ne!(before, wanted);

    // The plate takes keys where it stands, and a second where it is moved to.
    let edit = film
        .key(
            "setKeyed",
            PLATE,
            "position",
            json!({ "keyed": true, "frame": 14 }),
        )
        .unwrap();
    assert_eq!(edit["state"]["dirty"], false);
    assert_eq!(frames(&film.property(PLATE, "position", 14)), [14]);
    film.key(
        "setProperty",
        PLATE,
        "position",
        json!({ "value": [100, 30], "frame": 20 }),
    )
    .unwrap();
    film.key(
        "setEasing",
        PLATE,
        "position",
        json!({ "frame": 14, "easing": "ease-in-out" }),
    )
    .unwrap();
    film.key(
        "moveKey",
        PLATE,
        "position",
        json!({ "frame": 20, "to": 24 }),
    )
    .unwrap();
    assert_eq!(frames(&film.property(PLATE, "position", 14)), [14, 24]);
    // The mark's turn is held, keyed once more at the playhead and ended later.
    film.key(
        "setEasing",
        MARK,
        "rotation",
        json!({ "frame": 16, "easing": "hold" }),
    )
    .unwrap();
    film.ask(json!({ "op": "seek", "frame": 22 })).unwrap();
    film.key("setProperty", MARK, "rotation", json!({ "value": 30 }))
        .unwrap();
    film.key(
        "moveKey",
        MARK,
        "rotation",
        json!({ "frame": 28, "to": 34 }),
    )
    .unwrap();
    assert_eq!(film.everything(), wanted);
    // A new key leaves as the key before it does.
    assert_eq!(
        film.property(MARK, "rotation", 22)["keys"][1],
        json!({ "frame": 22, "value": 30.0, "easing": "hold" })
    );

    // Each request was one step.
    assert_eq!(film.undo_all(), 7);
    assert_eq!(film.everything(), before);
    assert!(!film.session.state().dirty);
    for _ in 0..7 {
        film.ask(json!({ "op": "redo" })).unwrap();
    }
    assert_eq!(film.everything(), wanted);

    let saved = film.ask(json!({ "op": "save" })).unwrap();
    assert_eq!(saved["dirty"], false);
    let mut reopened = Film {
        session: EditorSession::open(film.folder.path())?,
        folder: film.folder,
    };
    assert_eq!(reopened.everything(), wanted);
    Ok(())
}

#[test]
fn the_picture_follows_the_keys() -> Result<()> {
    let mut film = film("keys")?;
    film.key(
        "setKeyed",
        PLATE,
        "position",
        json!({ "keyed": true, "frame": 14 }),
    )
    .unwrap();
    film.key(
        "setProperty",
        PLATE,
        "position",
        json!({ "value": [200, 30], "frame": 24 }),
    )
    .unwrap();
    // The plate is 80 wide and 40 tall.
    assert_eq!(film.colour(14, 60, 50)?, PLATE_COLOUR);
    assert_eq!(film.colour(14, 260, 50)?, GROUND);
    assert_eq!(film.colour(24, 60, 50)?, GROUND);
    assert_eq!(film.colour(24, 260, 50)?, PLATE_COLOUR);
    // Half way there, and the pane says the same place.
    assert_eq!(
        film.property(PLATE, "position", 19)["value"],
        json!([120.0, 30.0])
    );
    assert_eq!(film.colour(19, 125, 50)?, PLATE_COLOUR);
    assert_eq!(film.colour(19, 195, 50)?, PLATE_COLOUR);
    assert_eq!(film.colour(19, 110, 50)?, GROUND);
    assert_eq!(film.colour(19, 205, 35)?, GROUND);
    // Held, it stays until the next key.
    film.key(
        "setEasing",
        PLATE,
        "position",
        json!({ "frame": 14, "easing": "hold" }),
    )
    .unwrap();
    assert_eq!(film.colour(23, 60, 50)?, PLATE_COLOUR);
    assert_eq!(film.colour(24, 260, 50)?, PLATE_COLOUR);
    Ok(())
}

#[test]
fn a_handle_sets_a_key_where_the_value_is_keyed() -> Result<()> {
    let mut film = film("keys")?;
    film.key(
        "setKeyed",
        PLATE,
        "position",
        json!({ "keyed": true, "frame": 14 }),
    )
    .unwrap();
    // A live move reports the value at the held frame while the accepted
    // property list still has only the original key.
    let revision = film.revision();
    film.ask(json!({
        "op": "beginTransform", "frame": 30, "point": [60,50], "pixel": 1,
    }))
    .unwrap();
    let moved = film
        .ask(json!({ "op": "updateTransform", "point": [85,90] }))
        .unwrap();
    let values = json!([{"layer":layer(PLATE), "values":{"position":[65.,70.]}}]);
    assert_eq!(moved["state"]["transform"]["previewValues"], values);
    assert_eq!(film.revision(), revision);
    let held = film.property(PLATE, "position", 30);
    assert_eq!(held["value"], json!([40., 30.]));
    assert_eq!(frames(&held), [14]);
    let done = film.ask(json!({ "op": "finishTransform" })).unwrap();
    assert_eq!(done["transformValues"], values);
    let position = film.property(PLATE, "position", 30);
    assert_eq!(frames(&position), [14, 30]);
    assert_eq!(position["value"], json!([65.0, 70.0]));
    assert_eq!(position["keys"][0]["value"], json!([40.0, 30.0]));
    // At a key, the handles change that key.
    film.ask(json!({
        "op": "transformLayer", "frame": 14, "layer": layer(PLATE),
        "matrix": [[1, 0, -10], [0, 1, 0]],
    }))
    .unwrap();
    let position = film.property(PLATE, "position", 14);
    assert_eq!(frames(&position), [14, 30]);
    assert_eq!(position["keys"][0]["value"], json!([30.0, 30.0]));
    // A value that is not keyed is set for every frame, as before.
    assert_eq!(film.property(PLATE, "rotation", 14)["state"], "default");
    // The mark turns by its keys, and a handle that turns it keys the turn.
    film.ask(json!({ "op": "select", "targets": [
        { "kind": "layer", "occurrence": "V1:card@12", "layers": MARK },
    ]}))
    .unwrap();
    // Half way through its turn, the middle of the mark is under its corner.
    let held = film
        .ask(json!({ "op": "handleAt", "frame": 22, "point": [210, 54] }))
        .unwrap();
    assert_eq!(held["handle"]["kind"], "move", "{held}");
    film.ask(json!({
        "op": "transformLayer", "frame": 22, "layer": layer(MARK),
        "matrix": [[1, 0, 6], [0, 1, 0]],
    }))
    .unwrap();
    // The move set the mark's place for every frame, and left its turn keyed.
    assert_eq!(
        film.property(MARK, "position", 22)["value"],
        json!([16.0, 10.0])
    );
    assert_eq!(frames(&film.property(MARK, "rotation", 22)), [16, 28]);
    Ok(())
}

#[test]
fn keys_switched_off_and_the_last_key_removed_leave_one_value() -> Result<()> {
    let mut film = film("keys")?;
    // Switched off half way through the turn, the mark keeps that turn.
    film.key(
        "setKeyed",
        MARK,
        "rotation",
        json!({ "keyed": false, "frame": 22 }),
    )
    .unwrap();
    let rotation = film.property(MARK, "rotation", 16);
    assert_eq!(rotation["state"], "written");
    assert_eq!(rotation["value"], 45.0);
    assert_eq!(rotation.get("keys"), None);
    film.ask(json!({ "op": "undo" })).unwrap();
    // A key removed leaves the other, and the last one leaves its value.
    film.key("removeKey", MARK, "rotation", json!({ "frame": 16 }))
        .unwrap();
    assert_eq!(frames(&film.property(MARK, "rotation", 16)), [28]);
    film.key("removeKey", MARK, "rotation", json!({ "frame": 28 }))
        .unwrap();
    let rotation = film.property(MARK, "rotation", 16);
    assert_eq!(rotation["state"], "written");
    assert_eq!(rotation["value"], 90.0);
    // Switching on what is on, or off what is off, changes nothing.
    let revision = film.revision();
    let same = film
        .key("setKeyed", MARK, "rotation", json!({ "keyed": false }))
        .unwrap();
    assert_eq!(same["change"], Value::Null);
    assert_eq!(film.revision(), revision);
    Ok(())
}

#[test]
fn a_key_moved_onto_another_takes_its_place() -> Result<()> {
    let mut film = film("keys")?;
    film.key(
        "setProperty",
        MARK,
        "rotation",
        json!({ "value": 30, "frame": 22 }),
    )
    .unwrap();
    assert_eq!(frames(&film.property(MARK, "rotation", 16)), [16, 22, 28]);
    film.key(
        "moveKey",
        MARK,
        "rotation",
        json!({ "frame": 22, "to": 28 }),
    )
    .unwrap();
    let rotation = film.property(MARK, "rotation", 28);
    assert_eq!(frames(&rotation), [16, 28]);
    assert_eq!(rotation["value"], 30.0);
    // A key may pass another, and may stand past where the layer shows.
    film.key(
        "moveKey",
        MARK,
        "rotation",
        json!({ "frame": 16, "to": 60 }),
    )
    .unwrap();
    assert_eq!(frames(&film.property(MARK, "rotation", 16)), [28, 60]);
    Ok(())
}

#[test]
fn a_dragged_number_sets_one_key_as_one_step() -> Result<()> {
    let mut film = film("keys")?;
    let before = film.everything();
    for angle in [10, 20, 30] {
        film.key(
            "setProperty",
            MARK,
            "rotation",
            json!({ "value": angle, "frame": 22, "continues": true }),
        )
        .unwrap();
    }
    let rotation = film.property(MARK, "rotation", 22);
    assert_eq!(frames(&rotation), [16, 22, 28]);
    assert_eq!(rotation["value"], 30.0);
    assert_eq!(film.undo_all(), 1);
    assert_eq!(film.everything(), before);
    // Back at the value the drag began with, there is no key and no step.
    for angle in [50, 45] {
        film.key(
            "setProperty",
            MARK,
            "rotation",
            json!({ "value": angle, "frame": 22, "continues": true }),
        )
        .unwrap();
    }
    assert!(!film.session.state().can_undo);
    assert_eq!(frames(&film.property(MARK, "rotation", 22)), [16, 28]);
    Ok(())
}

#[test]
fn a_wrong_request_about_a_key_is_refused_and_the_revision_stays() -> Result<()> {
    let mut film = film("keys")?;
    let revision = film.revision();
    let before = film.everything();
    let cases: [(&str, &[usize], &str, Value, &str, &str); 12] = [
        // A skew and a scale take no keys yet.
        (
            "setKeyed",
            PLATE,
            "skew",
            json!({ "keyed": true, "frame": 14 }),
            "notEditable",
            "cannot be keyed",
        ),
        (
            "setKeyed",
            PLATE,
            "scale",
            json!({ "keyed": true, "frame": 14 }),
            "notEditable",
            "cannot be keyed",
        ),
        // The card is not on screen at frame 3, and the mark not before 16.
        (
            "setKeyed",
            PLATE,
            "position",
            json!({ "keyed": true, "frame": 3 }),
            "notEditable",
            "does not show",
        ),
        (
            "setProperty",
            MARK,
            "rotation",
            json!({ "value": 10, "frame": 13 }),
            "notEditable",
            "does not show",
        ),
        (
            "setProperty",
            MARK,
            "rotation",
            json!({ "value": "ten", "frame": 20 }),
            "invalidValue",
            "a number",
        ),
        (
            "moveKey",
            MARK,
            "rotation",
            json!({ "frame": 17, "to": 20 }),
            "unknownKey",
            "no key at frame 17",
        ),
        (
            "moveKey",
            MARK,
            "rotation",
            json!({ "frame": 16, "to": 15 }),
            "invalidFrame",
            "before the layer's clock",
        ),
        (
            "removeKey",
            MARK,
            "rotation",
            json!({ "frame": 20 }),
            "unknownKey",
            "no key at frame 20",
        ),
        (
            "removeKey",
            PLATE,
            "position",
            json!({ "frame": 14 }),
            "notKeyed",
            "not keyed",
        ),
        (
            "setEasing",
            MARK,
            "rotation",
            json!({ "frame": 16, "easing": "bounce" }),
            "invalidValue",
            "one of linear",
        ),
        (
            "setEasing",
            MARK,
            "rotation",
            json!({ "frame": 16, "easing": { "cubic": [0, 0, 2, 1] } }),
            "invalidValue",
            "from 0 to 1",
        ),
        (
            "setEasing",
            MARK,
            "opacity",
            json!({ "frame": 16, "easing": "hold" }),
            "unknownProperty",
            "opacity",
        ),
    ];
    for (op, layers, name, more, code, said) in cases {
        let (refused, message) = film
            .key(op, layers, name, more.clone())
            .expect_err(&format!("{op} {name} {more} is refused"));
        assert_eq!(refused, code, "{op} {name} {more}: {message}");
        assert!(message.contains(said), "{op} {name} {more}: {message}");
    }
    assert_eq!(film.revision(), revision);
    assert!(!film.session.state().dirty);
    assert_eq!(film.everything(), before);
    // A curve of one's own is taken, and listed as it was given.
    film.key(
        "setEasing",
        MARK,
        "rotation",
        json!({ "frame": 16, "easing": { "cubic": [0.2, 0, 0.3, 1] } }),
    )
    .unwrap();
    assert_eq!(
        film.property(MARK, "rotation", 16)["keys"][0]["easing"],
        json!({ "cubic": [0.2, 0.0, 0.3, 1.0] })
    );
    Ok(())
}
