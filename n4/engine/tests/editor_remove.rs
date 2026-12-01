#![cfg(feature = "host-audio")]
//! Removing clips and layers, and what each choice leaves in the files.

use anyhow::{Context, Result, ensure};
use n4_engine::editor::{EditorCommand, EditorSession};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

const HEADER: &str = "composition fps 24/1 size 320x180\n";

const INDEX: &str = concat!(
    "composition fps 24/1 size 320x180\n",
    "# The opening card.\n",
    "[0,24) V1 card\n",
    "  [0,10) CAM wide\n",
    "  [10,24) CAM close\n",
    "[4,20) V2 badge  # starts under the opening card\n",
    "[8,40) A1 assets/tone.wav\n",
    "[24,48) V1 card\n",
    "[30,44) V2 badge\n",
    "[48,72) V1 card\n",
);

const CARD: &str = r##"<sequence background="#102030">
  <camera id="wide"/>
  <camera id="close"/>
  <!-- The plate. -->
  <rect name="Plate" position="40 30" width="80" height="40" fill="#ffba64"/>
  <g name="Marks" position="200 100">
    <rect name="Rule" width="60" height="4" fill="#ffffff"/>
    <rect name="Tick" position="0 10" width="4" height="20" fill="#ff0000"/>
  </g>
</sequence>
"##;

const BADGE: &str = r##"<sequence>
  <rect name="Badge" position="8 8" width="16" height="16" fill="#ffffff"/>
</sequence>
"##;

const PLATE: [u8; 4] = [0xff, 0xba, 0x64, 0xff];
const GROUND: [u8; 4] = [0x10, 0x20, 0x30, 0xff];

fn ffmpeg(arguments: &[&str], out: &Path) -> Result<()> {
    let made = Command::new("ffmpeg")
        .args(["-nostdin", "-v", "error", "-y"])
        .args(arguments)
        .arg(out)
        .output()
        .context("start ffmpeg to make test media")?;
    ensure!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    Ok(())
}

struct Film {
    folder: tempfile::TempDir,
    session: EditorSession,
}

fn film(index: &str) -> Result<Film> {
    let folder = tempfile::tempdir()?;
    let at = folder.path();
    fs::write(at.join("composition.timeline"), index)?;
    fs::write(at.join("card.xml"), CARD)?;
    fs::write(at.join("badge.xml"), BADGE)?;
    fs::create_dir(at.join("assets"))?;
    ffmpeg(
        &["-f", "lavfi", "-i", "sine=frequency=220:duration=2"],
        &at.join("assets/tone.wav"),
    )?;
    ffmpeg(
        &[
            "-f",
            "lavfi",
            "-i",
            "color=c=red:size=40x20",
            "-frames:v",
            "1",
        ],
        &at.join("assets/dot.png"),
    )?;
    let session = EditorSession::open(at)?;
    Ok(Film { folder, session })
}

fn clip(occurrence: &str) -> Value {
    json!({"kind": "placement", "occurrence": occurrence})
}

fn layer(occurrence: &str, layers: &[usize]) -> Value {
    json!({"kind": "layer", "occurrence": occurrence, "layers": layers})
}

impl Film {
    fn send(&mut self, mut command: Value) -> Result<Value> {
        command["revision"] = self.session.state().revision.into();
        let command: EditorCommand = serde_json::from_value(command)?;
        Ok(self.session.dispatch(command)?)
    }

    fn remove(&mut self, targets: Value, close: bool, attached: bool) -> Result<Value> {
        self.send(json!({"op": "remove", "targets": targets, "close": close, "attached": attached}))
    }

    fn saved(&mut self, name: &str) -> Result<String> {
        self.send(json!({"op": "save"}))?;
        Ok(fs::read_to_string(self.folder.path().join(name))?)
    }

    fn pixel(&mut self, frame: u32, point: [u32; 2]) -> Result<Value> {
        let seen = self.send(json!({"op": "render", "frame": frame, "points": [point]}))?;
        Ok(seen["pixels"][0].clone())
    }

    /// The saved film reads the same as a fresh open of what is now on disk.
    fn reopens(&self) -> Result<()> {
        let fresh = EditorSession::open(self.folder.path())?;
        assert_eq!(
            serde_json::to_value(fresh.inspection())?,
            serde_json::to_value(self.session.inspection())?
        );
        Ok(())
    }
}

#[test]
fn a_lifted_clip_leaves_a_gap_and_everything_else_where_it_was() -> Result<()> {
    let mut film = film(INDEX)?;
    film.send(json!({"op": "select", "target": clip("V1:card@24")}))?;
    // Without targets the selection is removed, and nothing is selected afterwards.
    let removed = film.send(json!({"op": "remove"}))?;
    assert_eq!(removed["state"]["selection"], Value::Null);
    assert_eq!(removed["state"]["canUndo"], true);
    assert_eq!(
        film.saved("composition.timeline")?,
        INDEX.replace("[24,48) V1 card\n", "")
    );
    film.reopens()?;
    // The gap is black, and the badge over it is still there.
    assert_eq!(film.pixel(30, [300, 170])?, json!([0, 0, 0, 0xff]));
    assert_eq!(film.pixel(30, [12, 12])?, json!([0xff, 0xff, 0xff, 0xff]));
    film.send(json!({"op": "undo"}))?;
    assert_eq!(film.saved("composition.timeline")?, INDEX);

    // An overlay and a sound go alone, whatever is asked for the film around them.
    film.remove(
        json!([clip("V2:badge@4"), clip("A1:tone.wav@8")]),
        true,
        true,
    )?;
    assert_eq!(
        film.saved("composition.timeline")?,
        INDEX
            .replace("[4,20) V2 badge  # starts under the opening card\n", "")
            .replace("[8,40) A1 assets/tone.wav\n", "")
    );
    film.reopens()?;
    Ok(())
}

#[test]
fn a_closed_gap_moves_the_film_up_and_takes_what_is_attached_when_asked() -> Result<()> {
    // As Final Cut Pro deletes: the film closes up, and what started under the shot goes with it.
    let mut magnetic = film(INDEX)?;
    magnetic.remove(json!([clip("V1:card@0")]), true, true)?;
    assert_eq!(
        magnetic.saved("composition.timeline")?,
        concat!(
            "composition fps 24/1 size 320x180\n",
            "[0,24) V1 card\n",
            "[6,20) V2 badge\n",
            "[24,48) V1 card\n",
        )
    );
    magnetic.reopens()?;
    assert_eq!(magnetic.session.inspection().duration, 48);
    // One undo brings back the shot, its cuts, its comment and what went with it.
    magnetic.send(json!({"op": "undo"}))?;
    assert_eq!(magnetic.saved("composition.timeline")?, INDEX);

    // As a ripple delete in Premiere and Resolve: the film closes up and nothing else is removed.
    // What started under the shot keeps its film frames.
    let mut tracks = film(INDEX)?;
    tracks.remove(json!([clip("V1:card@24")]), true, false)?;
    assert_eq!(
        tracks.saved("composition.timeline")?,
        INDEX.replace(
            "[24,48) V1 card\n[30,44) V2 badge\n[48,72) V1 card\n",
            "[24,48) V1 card\n[30,44) V2 badge\n"
        )
    );
    tracks.reopens()?;
    // The third card is what plays there now, and the film is a shot shorter.
    assert_eq!(tracks.session.inspection().duration, 48);
    Ok(())
}

#[test]
fn several_clips_go_in_one_step() -> Result<()> {
    let mut film = film(INDEX)?;
    let targets = json!([clip("V1:card@0"), clip("V2:badge@30"), clip("V1:card@48")]);
    film.remove(targets, true, false)?;
    assert_eq!(
        film.saved("composition.timeline")?,
        concat!(
            "composition fps 24/1 size 320x180\n",
            "[0,24) V1 card\n",
            "[4,20) V2 badge  # starts under the opening card\n",
            "[8,40) A1 assets/tone.wav\n",
        )
    );
    film.reopens()?;
    film.send(json!({"op": "undo"}))?;
    assert_eq!(film.session.state().can_undo, false);
    assert_eq!(film.saved("composition.timeline")?, INDEX);
    Ok(())
}

#[test]
fn what_cannot_go_is_refused_and_the_film_stays() -> Result<()> {
    let mut film = film(&format!("{HEADER}[0,24) V1 card\n  [0,24) CAM wide\n"))?;
    for (targets, complaint) in [
        (json!([clip("V1:card@0")]), "the last row of an index stays"),
        (
            json!([clip("V1:card@0/CAM:wide@0")]),
            "a camera cut is not removed",
        ),
        (
            json!([{"kind": "track", "scope": "root", "track": "V1"}]),
            "switched off, not removed",
        ),
        (json!([clip("V1:none@0")]), "unknown target"),
    ] {
        let error = film
            .remove(targets, false, false)
            .err()
            .context("accepted")?;
        assert!(format!("{error:#}").contains(complaint), "{error:#}");
    }
    assert_eq!(film.session.state().revision, 0);
    // With nothing selected there is nothing to remove.
    let nothing = film.send(json!({"op": "remove"}))?;
    assert_eq!(nothing["change"], Value::Null);
    Ok(())
}

#[test]
fn a_layer_leaves_its_artwork_in_every_use() -> Result<()> {
    let mut film = film(INDEX)?;
    assert_eq!(film.pixel(30, [80, 50])?, json!(PLATE));
    film.send(json!({"op": "select", "target": layer("V1:card@0", &[0])}))?;
    let removed = film.send(json!({"op": "remove"}))?;
    assert_eq!(removed["state"]["selection"], Value::Null);
    // The same artwork plays at frame 30, in another use.
    assert_eq!(film.pixel(30, [80, 50])?, json!(GROUND));
    assert_eq!(
        film.saved("card.xml")?,
        CARD.replace(
            "  <rect name=\"Plate\" position=\"40 30\" width=\"80\" height=\"40\" fill=\"#ffba64\"/>\n",
            ""
        )
    );
    assert_eq!(film.saved("composition.timeline")?, INDEX);
    film.reopens()?;
    film.send(json!({"op": "undo"}))?;
    assert_eq!(film.saved("card.xml")?, CARD);

    // A group goes with what is in it, also when one of those is named beside it.
    film.remove(
        json!([
            layer("V1:card@0", &[1, 1]),
            layer("V1:card@0", &[1]),
            layer("V1:card@0", &[0])
        ]),
        false,
        false,
    )?;
    let bare = film.saved("card.xml")?;
    assert!(!bare.contains("<rect") && !bare.contains("<g"), "{bare}");
    assert!(
        bare.contains("<!-- The plate. -->\n</sequence>\n"),
        "{bare}"
    );
    // The shot still states its ground, so its row stays.
    assert_eq!(film.saved("composition.timeline")?, INDEX);
    film.reopens()?;
    Ok(())
}

#[test]
fn the_one_layer_of_a_dropped_picture_takes_its_clip() -> Result<()> {
    let mut film = film(INDEX)?;
    film.send(json!({"op": "seek", "frame": 50}))?;
    // Dropped on the picture, the image is a layer in artwork of its own, and is selected.
    let placed = film.send(json!({
        "op": "placeMedia", "source": "assets/dot.png", "frame": 50, "point": [100, 90], "length": 12
    }))?;
    assert_eq!(placed["state"]["selection"], layer("V2:dot@50", &[0]));
    // Delete takes the clip away. The artwork the drop created was written
    // with the drop, and stays to be placed again.
    let removed = film.send(json!({"op": "remove"}))?;
    assert_eq!(removed["state"]["dirty"], false);
    assert_eq!(film.saved("composition.timeline")?, INDEX);
    assert!(film.folder.path().join("dot.xml").exists());

    // Dropped again, the picture gets artwork with a name of its own.
    film.send(json!({
        "op": "placeMedia", "source": "assets/dot.png", "frame": 50, "point": [100, 90], "length": 12
    }))?;
    assert!(
        film.saved("composition.timeline")?
            .ends_with("[50,62) V2 dot-2\n")
    );
    film.remove(json!([layer("V2:dot-2@50", &[0])]), false, false)?;
    assert_eq!(film.saved("composition.timeline")?, INDEX);
    assert!(film.folder.path().join("dot-2.xml").exists());
    let listed = film.send(json!({"op": "listMedia"}))?;
    let items = listed["items"].as_array().context("items")?;
    assert!(items.iter().any(|item| item["source"] == "dot"));
    assert!(items.iter().any(|item| item["source"] == "dot-2"));
    film.reopens()?;

    // Artwork placed twice keeps its rows when its one layer goes. Each then shows nothing.
    film.remove(json!([layer("V2:badge@4", &[0])]), false, false)?;
    assert_eq!(film.saved("badge.xml")?, "<sequence>\n</sequence>\n");
    assert_eq!(film.saved("composition.timeline")?, INDEX);
    film.reopens()?;
    Ok(())
}

#[test]
fn a_row_inside_a_composition_leaves_its_index_and_every_use() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let at = folder.path();
    fs::write(at.join("card.xml"), CARD)?;
    fs::write(at.join("badge.xml"), BADGE)?;
    fs::create_dir(at.join("part"))?;
    let part = format!("{HEADER}[0,12) V1 ../card\n[2,10) V2 ../badge\n[12,24) V1 ../card\n");
    fs::write(at.join("part/composition.timeline"), &part)?;
    let index = format!("{HEADER}[0,24) V1 part\n[24,48) V1 part\n");
    fs::write(at.join("composition.timeline"), &index)?;
    let session = EditorSession::open(at)?;
    let mut film = Film { folder, session };
    film.remove(json!([clip("V1:part@24/V2:badge@2")]), false, false)?;
    assert_eq!(
        film.saved("part/composition.timeline")?,
        part.replace("[2,10) V2 ../badge\n", "")
    );
    assert_eq!(film.saved("composition.timeline")?, index);
    let shown = serde_json::to_string(film.session.inspection())?;
    assert!(!shown.contains("badge@2"), "the row is still in a use");
    film.reopens()?;
    Ok(())
}
