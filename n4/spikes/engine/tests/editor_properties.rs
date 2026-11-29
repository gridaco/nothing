#![cfg(feature = "host-audio")]
//! Reading and setting the values of a layer.
//!
//! These tests ask through the editor's requests and never look at the text of
//! a file: a change of format leaves them as they are. The films they open are
//! files under `tests/films`, which a converter reaches like any other film.

use anyhow::Result;
use n4_engine::editor::{EditorCommand, EditorSession};
use serde_json::{Value, json};
use std::{fs, path::Path};

const PLATE: [u8; 3] = [0xff, 0xba, 0x64];

struct Film {
    folder: tempfile::TempDir,
    session: EditorSession,
}

/// Copy a film of `tests/films` to a folder of its own, with its font, and open it.
fn film(name: &str) -> Result<Film> {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let folder = tempfile::tempdir()?;
    for entry in fs::read_dir(here.join("tests/films").join(name))? {
        let entry = entry?;
        fs::copy(entry.path(), folder.path().join(entry.file_name()))?;
    }
    fs::copy(
        here.join("../examples/signal-atlas/assets/N4GridSans.ttf"),
        folder.path().join("N4GridSans.ttf"),
    )?;
    let session = EditorSession::open(folder.path())?;
    Ok(Film { folder, session })
}

fn layer(layers: &[usize]) -> Value {
    json!({ "occurrence": "V1:card@0", "layers": layers })
}

const TITLE: &[usize] = &[1];
const SPINNER: &[usize] = &[2, 0];
const EVERY_LAYER: [&[usize]; 4] = [&[0], TITLE, &[2], SPINNER];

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

    fn properties(&mut self, layers: &[usize]) -> Value {
        let reply = self
            .ask(json!({ "op": "properties", "layer": layer(layers) }))
            .expect("the layer lists its properties");
        reply["layers"][0].clone()
    }

    /// One property of a layer, as the list gives it.
    fn property(&mut self, layers: &[usize], name: &str) -> Value {
        let listed = self.properties(layers);
        let found = listed["properties"]
            .as_array()
            .unwrap()
            .iter()
            .find(|property| property["name"] == name);
        found.cloned().unwrap_or(Value::Null)
    }

    fn set(
        &mut self,
        layers: &[usize],
        name: &str,
        value: Value,
    ) -> Result<Value, (String, String)> {
        self.ask(json!({
            "op": "setProperty", "layer": layer(layers), "property": name, "value": value,
        }))
    }

    fn step(&mut self, layers: &[usize], name: &str, value: Value) -> Value {
        self.ask(json!({
            "op": "setProperty", "layer": layer(layers), "property": name, "value": value,
            "continues": true,
        }))
        .expect("a step of a run")
    }

    /// What every layer of the film has, which is the film as the model sees it.
    fn everything(&mut self) -> Vec<Value> {
        EVERY_LAYER
            .iter()
            .map(|layers| self.properties(layers))
            .collect()
    }

    fn colour(&mut self, x: usize, y: usize) -> Result<[u8; 3]> {
        let frame = self.session.render(self.revision(), 0)?;
        let at = (y * 320 + x) * 4;
        Ok([frame.rgba[at], frame.rgba[at + 1], frame.rgba[at + 2]])
    }
}

#[test]
fn a_layer_lists_every_property_of_its_kind_with_what_its_file_states() -> Result<()> {
    let mut film = film("properties")?;
    let title = film.properties(TITLE);
    assert_eq!(title["kind"], "text");
    assert_eq!(title["layer"], layer(TITLE));
    let names: Vec<&str> = title["properties"]
        .as_array()
        .unwrap()
        .iter()
        .map(|property| property["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "name", "position", "pivot", "rotation", "skew", "scale", "blend", "fill", "copy"
        ]
    );
    // A value the file states, with what the table says of the property.
    assert_eq!(
        film.property(TITLE, "position"),
        json!({
            "name": "position", "group": "transform", "type": "pair", "state": "written", "value": [40.0, 100.0],
            "default": [0.0, 0.0], "unit": "px", "keyable": true,
        })
    );
    // One it leaves out.
    assert_eq!(
        film.property(TITLE, "rotation"),
        json!({
            "name": "rotation", "group": "transform", "type": "number", "state": "default", "value": 0.0,
            "default": 0.0, "unit": "deg", "keyable": true,
        })
    );
    assert_eq!(
        film.property(TITLE, "blend"),
        json!({
            "name": "blend", "group": "compositing", "type": "choice", "state": "default", "value": "source-over",
            "default": "source-over",
            "choices": ["source-over", "multiply", "destination-out"], "keyable": false,
        })
    );
    assert_eq!(film.property(TITLE, "fill")["value"], "#ffffff");
    let copy = film.property(TITLE, "copy");
    assert_eq!(copy["value"], "FIELD NOTES");
    assert_eq!(copy["lines"], true);
    assert_eq!(
        film.property(TITLE, "skew")["range"],
        json!([-89.99, 89.99])
    );
    // A rectangle has a fill and no copy. A group has neither.
    assert_eq!(film.properties(&[0])["kind"], "rect");
    assert_eq!(film.property(&[0], "fill")["value"], "#ffba64");
    assert_eq!(film.property(&[0], "copy"), Value::Null);
    assert_eq!(film.properties(&[2])["kind"], "group");
    assert_eq!(film.property(&[2], "fill"), Value::Null);
    // A keyed value is said to be keyed, and has no one value to show.
    let keyed = film.property(SPINNER, "rotation");
    assert_eq!(keyed["state"], "keyed");
    assert_eq!(keyed.get("value"), None);
    Ok(())
}

#[test]
fn the_selection_lists_its_layers_and_nothing_else() -> Result<()> {
    let mut film = film("properties")?;
    let listed = film.ask(json!({ "op": "properties" })).unwrap();
    assert_eq!(listed["layers"], json!([]));
    film.ask(json!({
        "op": "select",
        "targets": [
            { "kind": "layer", "occurrence": "V1:card@0", "layers": [0] },
            { "kind": "placement", "occurrence": "V1:card@0" },
            { "kind": "layer", "occurrence": "V1:card@0", "layers": TITLE },
        ],
    }))
    .unwrap();
    let listed = film.ask(json!({ "op": "properties" })).unwrap();
    let kinds: Vec<&Value> = listed["layers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|layer| &layer["kind"])
        .collect();
    assert_eq!(kinds, ["rect", "text"]);
    let (code, _) = film
        .ask(json!({ "op": "properties", "layer": layer(&[9]) }))
        .unwrap_err();
    assert_eq!(code, "invalidTarget");
    Ok(())
}

#[test]
fn three_values_set_match_the_film_written_by_hand_through_undo_save_and_reopen() -> Result<()> {
    let mut film = film("properties")?;
    let mut by_hand = self::film("properties-edited")?;
    let wanted = by_hand.everything();
    let before = film.everything();
    assert_ne!(before, wanted);

    let edit = film.set(TITLE, "copy", json!("NIGHT & DAY")).unwrap();
    assert_eq!(edit["state"]["dirty"], true);
    film.set(TITLE, "fill", json!("#64baff")).unwrap();
    film.set(TITLE, "rotation", json!(-4)).unwrap();
    assert_eq!(film.everything(), wanted);
    assert_eq!(film.property(TITLE, "rotation")["state"], "written");

    // Each value was one step.
    for _ in 0..3 {
        film.ask(json!({ "op": "undo" })).unwrap();
    }
    assert!(!film.session.state().can_undo);
    assert_eq!(film.everything(), before);
    for _ in 0..3 {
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
fn the_picture_follows_a_value() -> Result<()> {
    let mut film = film("properties")?;
    assert_eq!(film.colour(60, 50)?, PLATE);
    film.set(&[0], "fill", json!("#3366cc")).unwrap();
    assert_eq!(film.colour(60, 50)?, [0x33, 0x66, 0xcc]);
    // Moved off the point, the plate shows what lies under it.
    film.set(&[0], "position", json!([200, 120])).unwrap();
    assert_eq!(film.colour(60, 50)?, [0x10, 0x20, 0x30]);
    assert_eq!(film.colour(220, 140)?, [0x33, 0x66, 0xcc]);
    // The handles of the layer start from the value the pane set.
    film.ask(json!({
        "op": "transformLayer", "frame": 0, "layer": layer(&[0]),
        "matrix": [[1, 0, -100], [0, 1, 0]],
    }))
    .unwrap();
    assert_eq!(
        film.property(&[0], "position")["value"],
        json!([100.0, 120.0])
    );
    Ok(())
}

#[test]
fn a_wrong_value_is_refused_and_the_revision_stays() -> Result<()> {
    let mut film = film("properties")?;
    let revision = film.revision();
    let before = film.everything();
    let cases: [(&[usize], &str, Value, &str, &str); 11] = [
        (TITLE, "rotation", json!("12"), "invalidValue", "a number"),
        (
            TITLE,
            "position",
            json!([1, 2, 3]),
            "invalidValue",
            "two numbers",
        ),
        (
            TITLE,
            "skew",
            json!(90),
            "invalidValue",
            "from -89.99 to 89.99",
        ),
        (TITLE, "scale", json!([0, 1]), "invalidValue", "zero"),
        (TITLE, "blend", json!("screen"), "invalidValue", "one of"),
        (TITLE, "fill", json!("blue"), "invalidValue", "#rrggbb"),
        // A text is drawn in an opaque colour.
        (TITLE, "fill", json!("#64baff80"), "invalidValue", "opaque"),
        (
            TITLE,
            "name",
            json!("two\nlines"),
            "invalidValue",
            "cannot be written",
        ),
        (TITLE, "opacity", json!(0.5), "unknownProperty", "opacity"),
        (&[0], "copy", json!("A"), "unknownProperty", "no copy"),
        (SPINNER, "rotation", json!(10), "notEditable", "keyed"),
    ];
    for (layers, name, value, code, said) in cases {
        let (refused, message) = film
            .set(layers, name, value.clone())
            .expect_err(&format!("{name}={value} is refused"));
        assert_eq!(refused, code, "{name}={value}: {message}");
        assert!(message.contains(said), "{name}={value}: {message}");
    }
    let (code, _) = film.set(&[9], "rotation", json!(10)).unwrap_err();
    assert_eq!(code, "invalidTarget");
    assert_eq!(film.revision(), revision);
    assert!(!film.session.state().dirty);
    assert_eq!(film.everything(), before);
    // The value a layer already has changes nothing.
    let same = film.set(TITLE, "copy", json!("FIELD NOTES")).unwrap();
    assert_eq!(same["change"], Value::Null);
    assert_eq!(film.revision(), revision);
    Ok(())
}

#[test]
fn a_run_of_changes_to_one_value_is_one_step_of_history() -> Result<()> {
    let mut film = film("properties")?;
    let before = film.everything();
    for angle in [5, 10, 15] {
        film.step(TITLE, "rotation", json!(angle));
    }
    assert_eq!(film.property(TITLE, "rotation")["value"], 15.0);
    film.ask(json!({ "op": "undo" })).unwrap();
    assert_eq!(film.everything(), before);
    assert!(!film.session.state().can_undo);
    film.ask(json!({ "op": "redo" })).unwrap();
    assert_eq!(film.property(TITLE, "rotation")["value"], 15.0);

    // A run on another value, or after another edit, is a step of its own.
    film.step(TITLE, "rotation", json!(20));
    film.step(TITLE, "fill", json!("#000000"));
    film.step(TITLE, "fill", json!("#111111"));
    film.set(&[0], "rotation", json!(1)).unwrap();
    film.step(TITLE, "fill", json!("#222222"));
    let mut steps = 0;
    while film.session.state().can_undo {
        film.ask(json!({ "op": "undo" })).unwrap();
        steps += 1;
    }
    // The first run, the turn to 20, the first fill run, the plate, the last fill.
    assert_eq!(steps, 5);
    assert_eq!(film.everything(), before);

    // A run that comes back to where it began leaves nothing to undo.
    film.step(TITLE, "rotation", json!(30));
    film.step(TITLE, "rotation", json!(60));
    assert!(film.session.state().can_undo);
    film.step(TITLE, "rotation", json!(0));
    assert!(!film.session.state().can_undo);
    assert!(!film.session.state().dirty);
    Ok(())
}
