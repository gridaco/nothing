#![cfg(feature = "host-audio")]
//! A session that writes as it goes, beside something else that writes the
//! same files.
//!
//! Each edit is in its file when it is finished. A change from outside is
//! read in, and an edit in the hand is made again on it: the last writer of a
//! value wins. A test here plays the other writer by rewriting a file, and
//! asks what the film holds through the editor's requests and a fresh open.

use anyhow::Result;
use n4_engine::editor::{EditorCommand, EditorSession};
use serde_json::{Value, json};
use std::{fs, path::Path, thread, time::Duration};

struct Film {
    folder: tempfile::TempDir,
    session: EditorSession,
}

/// Copy the film of the properties tests to a folder of its own and open it.
fn film() -> Result<Film> {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let folder = tempfile::tempdir()?;
    for entry in fs::read_dir(here.join("tests/films/properties"))? {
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

fn layer_target(layers: &[usize]) -> Value {
    json!({ "kind": "layer", "occurrence": "V1:card@0", "layers": layers })
}

const PLATE: &[usize] = &[0];
const TITLE: &[usize] = &[1];

fn property_of(session: &mut EditorSession, layers: &[usize], name: &str) -> Value {
    let revision = session.state().revision;
    let request = json!({ "op": "properties", "layer": layer(layers), "revision": revision });
    let reply = session
        .dispatch(serde_json::from_value(request).unwrap())
        .expect("the layer lists its properties");
    let found = reply["layers"][0]["properties"]
        .as_array()
        .unwrap()
        .iter()
        .find(|property| property["name"] == name);
    found.cloned().unwrap_or(Value::Null)
}

impl Film {
    /// Send a request as a host writes it, with the current revision.
    fn ask(&mut self, mut request: Value) -> Result<Value, (String, String)> {
        request["revision"] = self.session.state().revision.into();
        let command: EditorCommand = serde_json::from_value(request).expect("a known request");
        self.session
            .dispatch(command)
            .map_err(|error| (error.code.to_owned(), error.message))
    }

    fn set(&mut self, layers: &[usize], name: &str, value: Value) -> Value {
        self.ask(json!({
            "op": "setProperty", "layer": layer(layers), "property": name, "value": value,
        }))
        .unwrap()
    }

    fn property(&mut self, layers: &[usize], name: &str) -> Value {
        property_of(&mut self.session, layers, name)
    }

    /// The same property as a session opened now on what is on disk has it.
    fn on_disk(&self, layers: &[usize], name: &str) -> Result<Value> {
        let mut fresh = EditorSession::open(self.folder.path())?;
        Ok(property_of(&mut fresh, layers, name))
    }

    /// Something else rewrites the card, and the session reads it in.
    fn outside(&mut self, change: impl Fn(&str) -> String) -> Result<Value, (String, String)> {
        let card = self.folder.path().join("card.xml");
        let text = fs::read_to_string(&card).unwrap();
        let next = change(&text);
        assert_ne!(next, text, "the outside change changes nothing");
        fs::write(&card, next).unwrap();
        for _ in 0..500 {
            if let Some(taken) = self.session.poll_changes() {
                return taken.map_err(|error| (error.code.to_owned(), error.message));
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("the session did not see the outside change");
    }
}

/// The outside writer gives the title another colour.
fn green_title(text: &str) -> String {
    text.replace(r##"fill="#ffffff""##, r##"fill="#00ff00""##)
}

#[test]
fn a_finished_edit_is_on_disk_and_one_in_the_hand_is_not() -> Result<()> {
    let mut film = film()?;
    assert_eq!(film.session.state().autosave, true);
    // A typed value is written at once.
    let set = film.set(PLATE, "rotation", json!(15));
    assert_eq!(set["state"]["dirty"], false);
    assert_eq!(film.on_disk(PLATE, "rotation")?["value"], 15.0);
    // A gesture is written when it is let go, and no step of it before.
    film.ask(json!({ "op": "beginTransform", "frame": 0, "point": [200, 150] }))
        .unwrap();
    film.ask(json!({ "op": "select", "targets": [
        { "kind": "layer", "occurrence": "V1:card@0", "layers": TITLE },
    ]}))
    .unwrap();
    film.ask(json!({ "op": "beginTransform", "frame": 0, "point": [60, 110] }))
        .unwrap();
    let revision = film.session.state().revision;
    let step = film
        .ask(json!({ "op": "updateTransform", "point": [80, 110] }))
        .unwrap();
    assert_eq!(step["state"]["dirty"], false);
    assert_eq!(step["state"]["revision"], revision);
    assert_eq!(step["change"], Value::Null);
    assert_eq!(
        film.on_disk(TITLE, "position")?["value"],
        json!([40.0, 100.0])
    );
    let done = film.ask(json!({ "op": "finishTransform" })).unwrap();
    assert_eq!(done["state"]["dirty"], false);
    assert_eq!(done["state"]["revision"], revision + 1);
    assert_eq!(done["change"]["fromRevision"], revision);
    assert_eq!(
        film.on_disk(TITLE, "position")?["value"],
        json!([60.0, 100.0])
    );
    // A dragged number is written when its run ends.
    for angle in [5, 10] {
        film.ask(json!({
            "op": "setProperty", "layer": layer(TITLE), "property": "rotation", "value": angle,
            "continues": true,
        }))
        .unwrap();
    }
    assert_eq!(film.session.state().dirty, true);
    assert_eq!(film.on_disk(TITLE, "rotation")?["state"], "default");
    let ended = film.ask(json!({ "op": "endRun" })).unwrap();
    assert_eq!(ended["dirty"], false);
    assert_eq!(film.on_disk(TITLE, "rotation")?["value"], 10.0);
    // A run that came back to where it began leaves the file as it was.
    for angle in [30, 10] {
        film.ask(json!({
            "op": "setProperty", "layer": layer(PLATE), "property": "skew", "value": angle - 10,
            "continues": true,
        }))
        .unwrap();
    }
    film.ask(json!({ "op": "endRun" })).unwrap();
    assert_eq!(film.on_disk(PLATE, "skew")?["state"], "default");
    // An undo is an edit, and is written as one.
    film.ask(json!({ "op": "undo" })).unwrap();
    assert_eq!(film.on_disk(TITLE, "rotation")?["state"], "default");
    // Ended without notice, the session leaves every finished edit behind.
    let folder = film.folder;
    drop(film.session);
    let mut reopened = EditorSession::open(folder.path())?;
    assert_eq!(property_of(&mut reopened, PLATE, "rotation")["value"], 15.0);
    assert_eq!(
        property_of(&mut reopened, TITLE, "position")["value"],
        json!([60.0, 100.0])
    );
    Ok(())
}

#[test]
fn an_outside_change_under_a_gesture_leaves_both_changes() -> Result<()> {
    let mut film = film()?;
    film.ask(json!({ "op": "beginTransform", "frame": 0, "point": [60, 50] }))
        .unwrap();
    film.ask(json!({ "op": "updateTransform", "point": [72, 55] }))
        .unwrap();
    // The other writer changes another layer of the same file.
    let taken = film.outside(green_title).unwrap();
    assert_eq!(taken.get("notice"), None, "{taken}");
    assert_eq!(taken["state"]["transform"], Value::Null);
    assert_eq!(taken["state"]["dirty"], false);
    assert_eq!(taken["state"]["conflict"], false);
    // The move is made again on the new text, and both are in the file.
    for from_disk in [false, true] {
        let read = |film: &mut Film, layers: &[usize], name: &str| {
            if from_disk {
                film.on_disk(layers, name).unwrap()
            } else {
                film.property(layers, name)
            }
        };
        assert_eq!(
            read(&mut film, PLATE, "position")["value"],
            json!([52.0, 35.0])
        );
        assert_eq!(read(&mut film, TITLE, "fill")["value"], "#00ff00");
    }
    // The move is one step. Taken back, it leaves what came from outside.
    assert_eq!(film.session.state().can_undo, true);
    film.ask(json!({ "op": "undo" })).unwrap();
    assert_eq!(
        film.property(PLATE, "position")["value"],
        json!([40.0, 30.0])
    );
    assert_eq!(film.on_disk(TITLE, "fill")?["value"], "#00ff00");
    film.ask(json!({ "op": "redo" })).unwrap();
    assert_eq!(
        film.on_disk(PLATE, "position")?["value"],
        json!([52.0, 35.0])
    );
    Ok(())
}

#[test]
fn an_outside_change_under_a_dragged_number_keeps_the_number() -> Result<()> {
    let mut film = film()?;
    for angle in [5, 10] {
        film.ask(json!({
            "op": "setProperty", "layer": layer(PLATE), "property": "rotation", "value": angle,
            "continues": true,
        }))
        .unwrap();
    }
    let taken = film.outside(green_title).unwrap();
    assert_eq!(taken.get("notice"), None, "{taken}");
    // The number is still in the hand, on the film as it now is.
    assert_eq!(film.property(PLATE, "rotation")["value"], 10.0);
    assert_eq!(film.property(TITLE, "fill")["value"], "#00ff00");
    assert_eq!(film.on_disk(PLATE, "rotation")?["state"], "default");
    film.ask(json!({
        "op": "setProperty", "layer": layer(PLATE), "property": "rotation", "value": 15,
        "continues": true,
    }))
    .unwrap();
    film.ask(json!({ "op": "endRun" })).unwrap();
    assert_eq!(film.on_disk(PLATE, "rotation")?["value"], 15.0);
    assert_eq!(film.on_disk(TITLE, "fill")?["value"], "#00ff00");
    // The whole drag is still one step.
    film.ask(json!({ "op": "undo" })).unwrap();
    assert_eq!(film.property(PLATE, "rotation")["state"], "default");
    assert_eq!(film.session.state().can_undo, false);
    Ok(())
}

#[test]
fn the_last_writer_of_a_value_wins() -> Result<()> {
    let mut film = film()?;
    film.set(PLATE, "rotation", json!(10));
    film.ask(json!({ "op": "select", "targets": [
        { "kind": "layer", "occurrence": "V1:card@0", "layers": PLATE },
    ]}))
    .unwrap();
    // The other writer sets the same value after the person did.
    let taken = film
        .outside(|text| text.replace(r#"rotation="10""#, r#"rotation="25""#))
        .unwrap();
    assert_eq!(film.property(PLATE, "rotation")["value"], 25.0);
    // The plate is still the plate, and still selected.
    assert_eq!(taken["state"]["selection"], layer_target(PLATE));
    // And the person after that.
    film.set(PLATE, "rotation", json!(40));
    assert_eq!(film.on_disk(PLATE, "rotation")?["value"], 40.0);
    // History outlasts the outside change. A step taken back makes the
    // earlier value again, whoever wrote the one it replaces.
    film.ask(json!({ "op": "undo" })).unwrap();
    assert_eq!(film.property(PLATE, "rotation")["value"], 25.0);
    film.ask(json!({ "op": "undo" })).unwrap();
    assert_eq!(film.on_disk(PLATE, "rotation")?["state"], "default");
    film.ask(json!({ "op": "redo" })).unwrap();
    assert_eq!(film.on_disk(PLATE, "rotation")?["value"], 10.0);
    Ok(())
}

#[test]
fn an_undo_after_an_outside_change_leaves_what_came_from_outside() -> Result<()> {
    let mut film = film()?;
    film.set(TITLE, "copy", json!("NIGHT & DAY"));
    film.set(PLATE, "fill", json!("#3366cc"));
    film.outside(green_title).unwrap();
    film.outside(|text| text.replace(r#"position="40 30""#, r#"position="44 30""#))
        .unwrap();
    // Each of the person's edits goes back, and neither outside change does.
    film.ask(json!({ "op": "undo" })).unwrap();
    film.ask(json!({ "op": "undo" })).unwrap();
    assert_eq!(film.session.state().can_undo, false);
    assert_eq!(film.on_disk(TITLE, "copy")?["value"], "FIELD NOTES");
    assert_eq!(film.on_disk(PLATE, "fill")?["value"], "#ffba64");
    assert_eq!(film.on_disk(TITLE, "fill")?["value"], "#00ff00");
    assert_eq!(
        film.on_disk(PLATE, "position")?["value"],
        json!([44.0, 30.0])
    );
    Ok(())
}

#[test]
fn an_edit_whose_layer_is_gone_is_dropped_and_said() -> Result<()> {
    let mut film = film()?;
    film.set(TITLE, "fill", json!("#3366cc"));
    for angle in [5, 10] {
        film.ask(json!({
            "op": "setProperty", "layer": layer(TITLE), "property": "rotation", "value": angle,
            "continues": true,
        }))
        .unwrap();
    }
    // The other writer takes the plate out, so the title is the first layer
    // and a group stands where the title was.
    let taken = film
        .outside(|text| {
            let plate = text
                .lines()
                .find(|line| line.contains("name=\"Plate\""))
                .unwrap();
            text.replace(&format!("{plate}\n"), "")
        })
        .unwrap();
    let notice = taken["notice"].as_str().expect("the person is told");
    assert!(notice.contains("was dropped"), "{notice}");
    assert!(notice.contains("another layer"), "{notice}");
    assert_eq!(taken["state"]["dirty"], false);
    // The title is as the other writer left it: with the colour, without the turn.
    assert_eq!(film.property(&[0], "name")["value"], "Title");
    assert_eq!(film.property(&[0], "fill")["value"], "#3366cc");
    assert_eq!(film.property(&[0], "rotation")["state"], "default");
    // The step that set its colour names a place the title has left.
    let (code, message) = film.ask(json!({ "op": "undo" })).unwrap_err();
    assert_eq!(code, "stepLost");
    assert!(message.contains("another layer"), "{message}");
    assert_eq!(film.session.state().can_undo, false);
    assert_eq!(film.property(&[0], "fill")["value"], "#3366cc");
    Ok(())
}

#[test]
fn a_step_that_is_a_copy_of_files_does_not_outlast_an_outside_change() -> Result<()> {
    let mut film = film()?;
    film.set(PLATE, "rotation", json!(5));
    // A removed layer is kept in history as the files before it.
    film.ask(json!({ "op": "remove", "targets": [
        { "kind": "layer", "occurrence": "V1:card@0", "layers": [2, 0] },
    ]}))
    .unwrap();
    film.outside(green_title).unwrap();
    // Put back, those files would take the outside change away. The step is
    // gone, and the step that is an edit to a value is still there.
    film.ask(json!({ "op": "undo" })).unwrap();
    assert_eq!(film.session.state().can_undo, false);
    assert_eq!(film.property(PLATE, "rotation")["state"], "default");
    assert_eq!(film.on_disk(TITLE, "fill")?["value"], "#00ff00");
    let (code, _) = film
        .ask(json!({ "op": "properties", "layer": layer(&[2, 0]) }))
        .unwrap_err();
    assert_eq!(code, "invalidTarget");
    Ok(())
}

#[test]
fn a_broken_file_from_outside_is_refused_and_a_mended_one_is_read() -> Result<()> {
    let mut film = film()?;
    film.set(PLATE, "rotation", json!(5));
    let (_, message) = film
        .outside(|text| text.replace("</sequence>", ""))
        .unwrap_err();
    assert!(!message.is_empty());
    // The session keeps the film it had.
    assert_eq!(film.property(PLATE, "rotation")["value"], 5.0);
    film.outside(|text| format!("{}</sequence>\n", green_title(text)))
        .unwrap();
    assert_eq!(film.property(TITLE, "fill")["value"], "#00ff00");
    assert_eq!(film.property(PLATE, "rotation")["value"], 5.0);
    film.ask(json!({ "op": "undo" })).unwrap();
    assert_eq!(film.on_disk(PLATE, "rotation")?["state"], "default");
    Ok(())
}
