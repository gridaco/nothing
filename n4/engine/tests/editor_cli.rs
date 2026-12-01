#![cfg(feature = "host-audio")]

use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, BufRead, BufReader, Write},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc::{Receiver, channel},
    thread,
    time::Duration,
};

struct Client {
    child: Child,
    output: Receiver<io::Result<String>>,
    next_id: u64,
}

impl Client {
    fn open(project: &Path) -> Result<Self> {
        Self::open_with(project, &[])
    }

    fn open_with(project: &Path, flags: &[&str]) -> Result<Self> {
        let mut child = Command::new(env!("CARGO_BIN_EXE_n4"))
            .arg("editor")
            .args(flags)
            .arg(project)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let stdout = child.stdout.take().context("missing CLI output")?;
        let (send, output) = channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            output,
            next_id: 0,
        })
    }

    fn next(&self) -> Result<Value> {
        let line = self
            .output
            .recv_timeout(Duration::from_secs(20))
            .context("waiting for an editor message")??;
        serde_json::from_str(&line).with_context(|| format!("invalid JSONL output: {line}"))
    }

    fn request(&mut self, mut command: Value) -> Result<Value> {
        self.next_id += 1;
        command["id"] = json!(self.next_id);
        let input = self.child.stdin.as_mut().context("missing CLI input")?;
        writeln!(input, "{command}")?;
        input.flush()?;
        loop {
            let response = self.next()?;
            if response.get("event").is_none() {
                assert_eq!(response["id"], self.next_id);
                return Ok(response);
            }
        }
    }

    fn run(&mut self, command: Value) -> Result<Value> {
        let reply = self.request(command)?;
        ensure!(reply.get("error").is_none(), "{reply}");
        Ok(reply["result"].clone())
    }

    fn state(&mut self) -> Result<Value> {
        self.run(json!({"op":"getState"}))
    }

    fn set_v2(&mut self, enabled: bool) -> Result<Value> {
        let state = self.state()?;
        self.run(json!({
            "op":"setTrackEnabled", "revision":state["revision"], "scope":"root",
            "track":"V2", "enabled":enabled
        }))
    }

    fn pixel(&mut self, frame: u32) -> Result<Value> {
        let state = self.state()?;
        let result = self.run(json!({
            "op":"render", "revision":state["revision"], "frame":frame, "points":[[10,8]]
        }))?;
        Ok(result["pixels"][0].clone())
    }

    fn close(mut self) -> Result<()> {
        drop(self.child.stdin.take());
        ensure!(self.child.wait()?.success(), "editor did not exit cleanly");
        Ok(())
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn editor_cli_authors_and_projects_markers_through_shared_timeline_uses() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("composition.timeline");
    let child = dir.path().join("act/composition.timeline");
    fs::create_dir(dir.path().join("act"))?;
    let parent = "composition fps 24/1 size 64x36\n[0,8) V1 act in 4\n[8,16) V1 act\n";
    fs::write(&root, parent)?;
    fs::write(&child, "composition fps 24/1 size 64x36\n[0,16) V1 plate\n")?;
    fs::write(
        dir.path().join("act/plate.xml"),
        r##"<sequence background="#234567"/>"##,
    )?;
    let mut client = Client::open(&root)?;
    let add = client.run(json!({
        "op":"addMarker", "revision":0, "scope":"V1:act@0", "markerId":"dialogue",
        "span":{"kind":"range", "start":{"kind":"frames","frame":2}, "end":{"kind":"frames","frame":6}},
        "label":"Check dialogue"
    }))?;
    assert_eq!(
        add["change"]["damage"],
        json!({"picture":{"kind":"none"},"audio":{"kind":"none"}})
    );
    assert_eq!(add["state"]["selection"]["id"], "dialogue");
    assert_eq!(fs::read_to_string(&root)?, parent);
    assert!(
        fs::read_to_string(&child)?.contains("marker dialogue range [2f,6f) \"Check dialogue\"")
    );
    let projected = add["state"]["markers"]
        .as_array()
        .context("projected markers")?;
    assert_eq!(projected.len(), 2);
    assert_eq!(
        (projected[0]["start"].as_f64(), projected[0]["end"].as_f64()),
        (Some(0.), Some(2.))
    );
    assert_eq!(
        (projected[1]["start"].as_f64(), projected[1]["end"].as_f64()),
        (Some(10.), Some(14.))
    );
    let edited = client.run(json!({
        "op":"setMarker", "revision":1, "file":"act/composition.timeline", "markerId":"dialogue",
        "span":{"kind":"point","at":{"kind":"seconds","numerator":1,"denominator":4}}, "label":"Cue"
    }))?;
    let projected = edited["state"]["markers"]
        .as_array()
        .context("projected point markers")?;
    assert_eq!(
        projected
            .iter()
            .map(|cue| cue["start"].as_f64())
            .collect::<Vec<_>>(),
        [Some(2.), Some(14.)]
    );
    let removed = client.run(json!({"op":"remove","revision":2}))?;
    assert!(removed["state"]["markers"].is_null());
    let undone = client.run(json!({"op":"undo","revision":3}))?;
    assert_eq!(undone["state"]["selection"]["id"], "dialogue");
    let redone = client.run(json!({"op":"redo","revision":4}))?;
    assert!(redone["state"]["markers"].is_null());

    let placed = client.run(json!({
        "op":"addMarker", "revision":5, "scope":"root", "occurrence":"V1:act@0", "markerId":"first-use",
        "span":{"kind":"point","at":{"kind":"frames","frame":5}}
    }))?;
    let marker = &placed["state"]["markers"][0];
    assert_eq!(marker["start"].as_f64(), Some(1.));
    assert_eq!(marker["clip"], "V1:act@0");
    assert!(fs::read_to_string(&root)?.contains("\n  marker first-use at 5f"));

    let file = fs::read_to_string(&root)?;
    fs::write(&root, format!("{file}marker outside at 3f \"From file\"\n"))?;
    assert_eq!(client.next()?["event"], "stateChanged");
    let current = client.state()?;
    let undo = client.run(json!({"op":"undo", "revision":current["revision"]}))?;
    assert_eq!(undo["state"]["markers"][0]["id"], "outside");
    assert!(!fs::read_to_string(&root)?.contains("first-use"));
    let redo = client.run(json!({"op":"redo", "revision":undo["state"]["revision"]}))?;
    assert_eq!(redo["state"]["selection"]["id"], "first-use");
    assert!(fs::read_to_string(&root)?.contains("marker outside at 3f \"From file\""));
    client.close()?;
    let mut reopened = Client::open(&root)?;
    let state = reopened.state()?;
    assert_eq!(
        state["markers"]
            .as_array()
            .context("persisted markers")?
            .len(),
        2
    );
    assert_eq!(state["markers"][0]["id"], "first-use");
    reopened.close()
}

#[test]
fn editor_cli_does_not_restore_a_marker_to_a_replacement_source() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("composition.timeline");
    let header = "composition fps 24/1 size 64x36\n";
    for (folder, color) in [("original", "#234567"), ("replacement", "#fedcba")] {
        fs::create_dir(dir.path().join(folder))?;
        fs::write(
            dir.path().join(folder).join("plate.xml"),
            format!(r#"<sequence background="{color}"/>"#),
        )?;
    }
    fs::write(
        &root,
        format!("{header}[0,8) V1 original/plate\n  marker cue at 2f\n"),
    )?;
    let mut client = Client::open(&root)?;
    client.run(json!({
        "op":"remove", "revision":0, "targets":[
            {"kind":"marker", "file":"composition.timeline", "id":"cue"}
        ]
    }))?;

    // An unrelated ruler cue and a tail trim keep the source occurrence.
    let updated =
        format!("{header}marker outside at 1f\n[0,10) V1 original/plate  # Keep this trim\n");
    fs::write(&root, &updated)?;
    assert_eq!(client.next()?["event"], "stateChanged");
    let current = client.state()?;
    let undone = client.run(json!({"op":"undo", "revision":current["revision"]}))?;
    assert_eq!(
        fs::read_to_string(&root)?,
        format!("{updated}  marker cue at 2f\n")
    );
    client.run(json!({"op":"redo", "revision":undone["state"]["revision"]}))?;

    // The old leaf-based occurrence address still exists after a source swap.
    let replacement = updated.replace("original/plate", "replacement/plate");
    fs::write(&root, &replacement)?;
    assert_eq!(client.next()?["event"], "stateChanged");
    let current = client.state()?;
    assert_eq!(current["canUndo"], true);
    let undo = client.request(json!({"op":"undo", "revision":current["revision"]}))?;
    assert_eq!(undo["error"]["code"], "stepLost");
    assert!(
        undo["error"]["message"]
            .as_str()
            .context("lost marker step message")?
            .contains("different source")
    );
    assert_eq!(fs::read_to_string(&root)?, replacement);
    let after = client.state()?;
    assert_eq!(after["canUndo"], false);
    assert!(after["hudVersion"].as_u64() > current["hudVersion"].as_u64());
    client.close()
}

#[test]
fn editor_cli_picks_and_persists_root_track_visibility() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let master = directory.path().join("composition.timeline");
    let folder = directory.path().to_path_buf();
    let original = concat!(
        "composition fps 24/1 size 64x36\r\n",
        "# Keep the review notes and repeated overlays.\r\n",
        "[0,4) V1 plate\r\n[0,4) V2 badge\r\n",
        "[4,8) V1 section\r\n",
        "[8,12) V1 plate\r\n[8,12) V2 badge\r\n",
    );
    fs::write(&master, original)?;
    // The section is a composition of its own, which places files of the film.
    fs::create_dir_all(folder.join("section"))?;
    fs::write(
        folder.join("section/composition.timeline"),
        "composition fps 24/1 size 64x36\r\n[0,4) V1 ../plate\r\n[0,4) V2 ../nested\r\n",
    )?;
    for (name, color) in [
        ("plate", "#ff0000"),
        ("badge", "#00ff00"),
        ("nested", "#0000ff"),
    ] {
        let background = if name == "plate" {
            r##" background="#000000""##
        } else {
            ""
        };
        fs::write(
            folder.join(format!("{name}.xml")),
            format!(
                r#"<sequence{background}><rect x="4" y="4" width="24" height="16" fill="{color}"/></sequence>"#
            ),
        )?;
    }

    let mut client = Client::open(directory.path())?;
    let malformed = client.request(json!({"op":"unknown"}))?;
    assert_eq!(malformed["error"]["code"], "invalidRequest");
    let initial = client.state()?;
    let revision = &initial["revision"];
    let first =
        client.run(json!({"op":"hitTest", "revision":revision, "frame":2, "point":[10,8]}))?;
    let reprise =
        client.run(json!({"op":"hitTest", "revision":revision, "frame":10, "point":[10,8]}))?;
    assert_eq!(first["indeterminate"], false);
    assert_eq!(
        first["hits"][0],
        json!({"occurrence":"V2:badge@0","layers":[0]})
    );
    assert_eq!(
        first["hits"][1],
        json!({"occurrence":"V1:plate@0","layers":[0]})
    );
    assert_eq!(
        reprise["hits"][0],
        json!({"occurrence":"V2:badge@8","layers":[0]})
    );
    let selected = json!({"kind":"layer","occurrence":"V2:badge@0","layers":[0]});
    client.run(json!({"op":"seek", "frame":2}))?;
    let placement = client.run(json!({
        "op":"select", "revision":revision, "target":{"kind":"placement","occurrence":"V2:badge@0"}
    }))?;
    assert_eq!(placement["selectionSource"]["file"], "composition.timeline");
    let picked = client.run(json!({
        "op":"selectAt", "revision":revision, "frame":2, "point":[10,8]
    }))?;
    assert_eq!(picked["selection"], selected);
    assert_eq!(picked["selectionSource"]["file"], "badge.xml");
    client.run(json!({"op":"clearSelection"}))?;
    client.run(json!({"op":"select", "revision":revision, "target":selected}))?;
    let state = client.state()?;
    assert_eq!(state["frame"], 2);
    assert_eq!(state["selection"], selected);
    assert_eq!(state["revision"], *revision);
    assert_eq!(state["canUndo"], true);
    let geometry = client.run(json!({
        "op":"layerGeometry", "revision":revision, "frame":2, "layer":first["hits"][0]
    }))?;
    assert_eq!(geometry["target"], first["hits"][0]);
    assert!(geometry["compositionQuad"].is_array());

    let hover = client.run(json!({"op":"hoverAt","revision":revision,"frame":2,"point":[10,8]}))?;
    assert!(hover["hover"].is_null());
    client.run(json!({"op":"clearSelection"}))?;
    let hover = client.run(json!({"op":"hoverAt","revision":revision,"frame":2,"point":[10,8]}))?;
    assert_eq!(hover["hover"], first["hits"][0]);
    assert_eq!(hover["selections"], json!([]));
    let began = client.run(json!({
        "op":"beginMarquee","revision":revision,"frame":2,"point":[30,24]
    }))?;
    assert!(began["marquee"].is_null());
    assert!(began["hover"].is_null());
    let moved = client.run(json!({"op":"updateMarquee","revision":revision,"point":[-10,-5]}))?;
    assert_eq!(moved["marquee"], json!([0.0, 0.0, 30.0, 24.0]));
    assert_eq!(moved["selections"], json!([]));
    let finished =
        client.run(json!({"op":"finishMarquee","revision":revision,"point":[-10,-5]}))?;
    assert!(finished["marquee"].is_null());
    assert_eq!(
        finished["selections"],
        json!([selected, {"kind":"layer","occurrence":"V1:plate@0","layers":[0]}])
    );
    assert_eq!(finished["selection"], selected);
    assert_eq!(finished["revision"], *revision);
    assert_eq!(finished["canUndo"], true);
    client.run(json!({"op":"beginMarquee","revision":revision,"frame":2,"point":[0,0]}))?;
    client.run(json!({"op":"updateMarquee","revision":revision,"point":[30,24]}))?;
    let cancelled = client.run(json!({"op":"cancelMarquee","revision":revision}))?;
    assert!(cancelled["marquee"].is_null());
    assert_eq!(cancelled["selections"], finished["selections"]);
    client.run(json!({"op":"beginMarquee","revision":revision,"frame":2,"point":[10,8]}))?;
    let clicked = client.run(json!({"op":"finishMarquee","revision":revision,"point":[11,8]}))?;
    assert_eq!(clicked["selections"], json!([selected]));

    assert_eq!(client.pixel(2)?, json!([0, 255, 0, 255]));
    assert_eq!(client.pixel(6)?, json!([0, 0, 255, 255]));
    let disabled = client.set_v2(false)?;
    assert_eq!(disabled["state"]["dirty"], false);
    assert_eq!(disabled["state"]["autosave"], true);
    assert_eq!(disabled["state"]["canUndo"], true);
    client.set_v2(false)?;
    assert_eq!(client.state()?["revision"], disabled["state"]["revision"]);
    assert_eq!(
        disabled["change"]["damage"]["picture"]["ranges"],
        json!([[0, 4], [8, 12]])
    );
    assert_eq!(disabled["change"]["damage"]["audio"]["kind"], "none");
    // The switch is in the index as soon as it is made.
    assert_ne!(fs::read_to_string(&master)?, original);
    assert_eq!(client.pixel(2)?, json!([255, 0, 0, 255]));
    assert_eq!(client.pixel(6)?, json!([0, 0, 255, 255]));
    let hidden = client.run(json!({
        "op":"hitTest", "revision":disabled["state"]["revision"], "frame":2, "point":[10,8]
    }))?;
    assert_eq!(
        hidden["hits"],
        json!([{"occurrence":"V1:plate@0","layers":[0]}])
    );
    let revision = &disabled["state"]["revision"];
    client.run(json!({"op":"beginMarquee","revision":revision,"frame":2,"point":[0,0]}))?;
    let finished = client.run(json!({"op":"finishMarquee","revision":revision,"point":[30,24]}))?;
    assert_eq!(
        finished["selections"],
        json!([{"kind":"layer","occurrence":"V1:plate@0","layers":[0]}])
    );

    let selection_undo = client.run(json!({"op":"undo","revision":revision}))?;
    assert_eq!(selection_undo["state"]["revision"], *revision);
    assert_eq!(selection_undo["state"]["selection"], selected);
    assert_eq!(selection_undo["change"], Value::Null);
    assert_eq!(client.pixel(2)?, json!([255, 0, 0, 255]));
    let undone = client.run(json!({"op":"undo","revision":revision}))?;
    assert_eq!(undone["state"]["dirty"], false);
    assert_eq!(client.pixel(2)?, json!([0, 255, 0, 255]));
    let redone = client.run(json!({"op":"redo","revision":undone["state"]["revision"]}))?;
    client.run(json!({"op":"save","revision":redone["state"]["revision"]}))?;
    assert_eq!(client.state()?["dirty"], false);
    assert_eq!(
        fs::read_to_string(&master)?,
        original.replacen("\r\n", "\r\ntrack V2 off\r\n", 1)
    );
    // An undo is written as an edit is.
    let after_save = client.run(json!({"op":"undo","revision":redone["state"]["revision"]}))?;
    assert_eq!(after_save["state"]["dirty"], false);
    assert_eq!(fs::read_to_string(&master)?, original);
    let back_to_save =
        client.run(json!({"op":"redo","revision":after_save["state"]["revision"]}))?;
    assert_eq!(back_to_save["state"]["dirty"], false);
    // A write from outside is read in. The session keeps nothing against it.
    let shorter = fs::read_to_string(&master)?.replace("[8,12) V2 badge", "[8,11) V2 badge");
    fs::write(&master, &shorter)?;
    assert_eq!(client.next()?["event"], "stateChanged");
    let taken = client.state()?;
    assert_eq!(taken["dirty"], false);
    assert_eq!(taken["conflict"], false);
    assert_eq!(fs::read_to_string(&master)?, shorter);
    fs::write(
        &master,
        original.replacen("\r\n", "\r\ntrack V2 off\r\n", 1),
    )?;
    assert_eq!(client.next()?["event"], "stateChanged");
    client.close()?;

    // A host that keeps a draft until Save is stopped by a write from outside.
    let mut reopened = Client::open_with(&master, &["--manual-save"])?;
    let state = reopened.state()?;
    let root_v2 = state["tracks"]
        .as_array()
        .context("missing tracks")?
        .iter()
        .find(|lane| lane["scope"] == "root" && lane["track"] == "V2")
        .context("missing root V2")?;
    assert_eq!(root_v2["enabled"], false);
    assert_eq!(reopened.pixel(2)?, json!([255, 0, 0, 255]));
    assert_eq!(reopened.pixel(6)?, json!([0, 0, 255, 255]));

    reopened.set_v2(true)?;
    let external = fs::read_to_string(&master)?.replace("[0,4) V2 badge", "[0,3) V2 badge");
    fs::write(&master, &external)?;
    assert_eq!(reopened.next()?["event"], "stateChanged");
    let conflicted = reopened.state()?;
    assert_eq!(conflicted["dirty"], true);
    assert_eq!(conflicted["conflict"], true);
    let rejected = reopened.request(json!({"op":"save","revision":conflicted["revision"]}))?;
    assert!(rejected.get("error").is_some(), "{rejected}");
    assert_eq!(fs::read_to_string(&master)?, external);
    assert_eq!(reopened.pixel(2)?, json!([0, 255, 0, 255]));
    reopened.run(json!({
        "op":"reload", "revision":conflicted["revision"], "discardChanges":true
    }))?;
    let reloaded = reopened.state()?;
    assert_eq!(reloaded["dirty"], false);
    assert_eq!(reloaded["conflict"], false);
    assert_eq!(reloaded["canUndo"], false);
    assert_eq!(reopened.pixel(2)?, json!([255, 0, 0, 255]));

    let picked = reopened.run(json!({
        "op":"selectAt", "revision":reloaded["revision"], "frame":2, "point":[10,8]
    }))?;
    assert_eq!(picked["selection"]["occurrence"], "V1:plate@0");
    let plate = folder.join("plate.xml");
    let artwork = fs::read_to_string(&plate)?;
    let rect = artwork
        .split_once("<rect")
        .unwrap()
        .1
        .split_once("</sequence>")
        .unwrap()
        .0;
    fs::write(
        &plate,
        artwork.replace("</sequence>", &format!("<rect{rect}</sequence>")),
    )?;
    assert_eq!(reopened.next()?["event"], "stateChanged");
    assert!(reopened.state()?["selection"].is_null());
    reopened.close()
}

const VIEWPORT_INDEX: &str = "composition fps 24/1 size 320x180\n[0,24) V1 card\n";
const VIEWPORT_CARD: &str = r##"<sequence background="#102030">
  <rect name="First" position="20 20" width="30" height="30" fill="#ffba64"/>
  <g name="Outer" position="80 20">
    <g name="Inner">
      <rect name="Leaf" width="52" height="48" fill="#ffffff"/>
    </g>
  </g>
  <rect name="Tiny" position="210 20" width="8" height="8" fill="#00ff00"/>
</sequence>
"##;
const VIEWPORT_BADGE: &str =
    r##"<sequence><rect x="8" y="8" width="10" height="10" fill="#111111"/></sequence>"##;

fn viewport_film() -> Result<tempfile::TempDir> {
    let folder = tempfile::tempdir()?;
    fs::write(folder.path().join("composition.timeline"), VIEWPORT_INDEX)?;
    fs::write(folder.path().join("card.xml"), VIEWPORT_CARD)?;
    Ok(folder)
}

fn viewport(client: &mut Client, phase: &str, fields: Value) -> Result<Value> {
    let mut request = json!({
        "op":"viewportInput", "revision":client.state()?["revision"], "frame":0, "phase":phase
    });
    request
        .as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    Ok(client.run(request)?["state"].clone())
}

fn viewport_tap(
    client: &mut Client,
    pointer: u32,
    point: [u32; 2],
    time: u32,
    shift: bool,
    deep: bool,
) -> Result<Value> {
    viewport(
        client,
        "down",
        json!({
            "pointer":pointer,"point":point,"time":time,"shift":shift,"deep":deep,"pixel":1
        }),
    )?;
    viewport(
        client,
        "up",
        json!({
            "pointer":pointer,"point":point,"time":time + 10,"travel":0,"shift":shift
        }),
    )
}

fn selected_layers(state: &Value) -> Vec<Value> {
    state["selections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|target| target["layers"].clone())
        .collect()
}

#[test]
fn selection_history_preserves_order_and_document_redo() -> Result<()> {
    let film = viewport_film()?;
    let mut client = Client::open(film.path())?;
    let artwork = film.path().join("card.xml");
    let layer = |index| json!({"kind":"layer", "occurrence":"V1:card@0", "layers":[index]});
    let initial = client.state()?;
    let revision = &initial["revision"];
    let targets = json!([layer(2), layer(0)]);
    for _ in 0..2 {
        client.run(json!({"op":"select", "revision":revision, "targets":targets}))?;
    }

    client.run(json!({"op":"seek", "frame":7}))?;
    let cleared = client.run(json!({"op":"undo", "revision":revision}))?;
    assert_eq!(cleared["state"]["selections"], json!([]));
    assert_eq!(cleared["state"]["canUndo"], false);
    assert_eq!(cleared["state"]["revision"], *revision);
    assert_eq!(cleared["state"]["frame"], 7);
    assert_eq!(cleared["state"]["dirty"], false);
    assert_eq!(cleared["change"], Value::Null);
    let restored = client.run(json!({"op":"redo", "revision":revision}))?;
    assert_eq!(restored["state"]["selections"], targets);
    assert_eq!(restored["state"]["selection"], layer(2));
    assert_eq!(restored["state"]["revision"], *revision);
    assert_eq!(restored["state"]["frame"], 7);
    assert_eq!(restored["change"], Value::Null);
    assert_eq!(fs::read_to_string(&artwork)?, VIEWPORT_CARD);

    let removed = client.run(json!({"op":"remove", "revision":revision}))?;
    assert_eq!(removed["state"]["selections"], json!([]));
    let undone = client.run(json!({"op":"undo", "revision":removed["state"]["revision"]}))?;
    assert_eq!(undone["state"]["selections"], targets);
    assert_eq!(fs::read_to_string(&artwork)?, VIEWPORT_CARD);
    let revision = &undone["state"]["revision"];
    client.run(json!({"op":"undo", "revision":revision}))?;
    let picked = client.run(json!({"op":"select", "revision":revision, "target":layer(1)}))?;
    assert_eq!(picked["canRedo"], true);
    let redone = client.run(json!({"op":"redo", "revision":revision}))?;
    assert_eq!(redone["state"]["canRedo"], false);
    assert_eq!(redone["state"]["selections"], json!([]));
    assert!(redone["change"].is_object(), "redo must reach the deletion");
    let remaining = fs::read_to_string(&artwork)?;
    assert!(remaining.contains("Outer"));
    assert!(!remaining.contains("First"));
    assert!(!remaining.contains("Tiny"));
    client.close()
}

#[test]
fn a_document_edit_uses_the_selection_from_before_an_interrupted_press() -> Result<()> {
    let film = viewport_film()?;
    let mut client = Client::open(film.path())?;
    let selected = viewport_tap(&mut client, 1, [35, 35], 0, false, false)?;
    assert_eq!(selected_layers(&selected), [json!([0])]);

    let down = viewport(
        &mut client,
        "down",
        json!({"pointer":2,"point":[214,24],"time":500,"pixel":1}),
    )?;
    assert_eq!(selected_layers(&down), [json!([2])]);
    let edit = client.run(json!({
        "op":"setProperty", "revision":down["revision"], "property":"fill", "value":"#ffffff",
        "layer":{"occurrence":"V1:card@0","layers":[0]}
    }))?;
    assert_eq!(edit["state"]["viewportGesture"], Value::Null);
    assert_eq!(edit["state"]["selections"], selected["selections"]);
    let undone = client.run(json!({"op":"undo", "revision":edit["state"]["revision"]}))?;
    assert_eq!(undone["state"]["selections"], selected["selections"]);

    let down = viewport(
        &mut client,
        "down",
        json!({"pointer":3,"point":[214,24],"time":1000,"pixel":1}),
    )?;
    let removed = client.run(json!({"op":"remove", "revision":down["revision"]}))?;
    assert_eq!(removed["state"]["selections"], json!([]));
    let artwork = fs::read_to_string(film.path().join("card.xml"))?;
    assert!(!artwork.contains("First"));
    assert!(artwork.contains("Tiny"));
    let undone = client.run(json!({"op":"undo", "revision":removed["state"]["revision"]}))?;
    assert_eq!(undone["state"]["selections"], selected["selections"]);
    client.close()
}

#[test]
fn a_media_drop_restores_selection_on_both_sides_of_history() -> Result<()> {
    let film = viewport_film()?;
    fs::write(film.path().join("badge.xml"), VIEWPORT_BADGE)?;
    let mut client = Client::open(film.path())?;
    let master = film.path().join("composition.timeline");
    let initial = client.state()?;
    let revision = &initial["revision"];
    let card = json!({"kind":"placement", "occurrence":"V1:card@0"});
    client.run(json!({"op":"select", "revision":revision, "target":card}))?;
    let drop = client.run(json!({
        "op":"placeMedia", "revision":revision, "source":"badge", "track":"V2", "frame":0, "length":6
    }))?;
    let inserted = json!({"kind":"placement", "occurrence":"V2:badge@0"});
    assert_eq!(drop["state"]["selection"], inserted);
    let with_drop = fs::read_to_string(&master)?;
    let undo = client.run(json!({"op":"undo", "revision":drop["state"]["revision"]}))?;
    assert_eq!(undo["state"]["selection"], card);
    assert_eq!(fs::read_to_string(&master)?, VIEWPORT_INDEX);
    let redo = client.run(json!({"op":"redo", "revision":undo["state"]["revision"]}))?;
    assert_eq!(redo["state"]["selection"], inserted);
    assert_eq!(fs::read_to_string(&master)?, with_drop);
    client.close()
}

#[test]
fn selection_history_cannot_retarget_a_replacement_after_external_reload() -> Result<()> {
    let film = viewport_film()?;
    fs::write(
        film.path().join("composition.timeline"),
        format!("{VIEWPORT_INDEX}[0,6) V2 badge\n"),
    )?;
    let badge = film.path().join("badge.xml");
    fs::write(&badge, VIEWPORT_BADGE)?;
    let mut client = Client::open(film.path())?;
    let artwork = film.path().join("card.xml");
    let initial = client.state()?;
    let revision = &initial["revision"];
    let first = json!({"kind":"layer", "occurrence":"V1:card@0", "layers":[0]});
    client.run(json!({"op":"select", "revision":revision, "target":first}))?;
    client.run(json!({"op":"clearSelection"}))?;

    fs::write(&badge, VIEWPORT_BADGE.replace("#111111", "#222222"))?;
    assert_eq!(client.next()?["event"], "stateChanged");
    let unrelated = client.state()?;
    let restored = client.run(json!({"op":"undo", "revision":unrelated["revision"]}))?;
    assert_eq!(restored["state"]["selection"], first);
    assert_eq!(restored["state"]["revision"], unrelated["revision"]);
    client.run(json!({"op":"redo", "revision":unrelated["revision"]}))?;

    let outside = VIEWPORT_CARD
        .replace("First", "Replacement")
        .replace("#ffba64", "#333333");
    fs::write(&artwork, &outside)?;
    assert_eq!(client.next()?["event"], "stateChanged");
    let taken = client.state()?;
    assert_eq!(taken["selection"], Value::Null);
    for op in ["undo", "redo"] {
        let result = client.run(json!({"op":op, "revision":taken["revision"]}))?;
        assert_eq!(result["state"]["selections"], json!([]));
        assert_eq!(result["state"]["revision"], taken["revision"]);
        assert_eq!(result["change"], Value::Null);
    }
    assert_eq!(fs::read_to_string(&artwork)?, outside);
    client.close()
}

#[test]
fn the_editor_pipe_nudges_multiple_layers_in_one_revision() -> Result<()> {
    let film = viewport_film()?;
    let mut client = Client::open(film.path())?;
    let revision = client.state()?["revision"].clone();
    let artwork = film.path().join("card.xml");
    let sample = |client: &mut Client, revision: &Value| {
        client.run(
            json!({"op":"render", "frame":0, "revision":revision, "points":[[20,24],[218,24]]}),
        )
    };
    let parked = sample(&mut client, &revision)?;
    let selected = client.run(json!({
        "op":"select", "revision":revision, "targets":[
            {"kind":"layer", "occurrence":"V1:card@0", "layers":[0]},
            {"kind":"layer", "occurrence":"V1:card@0", "layers":[2]}
        ]
    }))?;
    let moved = client.run(json!({
        "op":"nudgeSelection", "revision":selected["revision"], "frame":0, "delta":[1,-2]
    }))?;
    let state = &moved["state"];
    assert_eq!(
        state["revision"].as_u64(),
        selected["revision"].as_u64().map(|revision| revision + 1)
    );
    assert_eq!(selected_layers(state), [json!([0]), json!([2])]);
    assert_eq!(
        fs::read_to_string(&artwork)?,
        VIEWPORT_CARD
            .replace("20 20", "21 18")
            .replace("210 20", "211 18"),
    );
    let updated = sample(&mut client, &state["revision"])?;
    assert_ne!(updated["pixels"], parked["pixels"]);
    assert_eq!(updated["trace"]["worker"], parked["trace"]["worker"]);
    let restored = client.run(json!({"op":"undo", "revision":state["revision"]}))?;
    assert_eq!(restored["state"]["selections"], selected["selections"]);
    let cleared = client.run(json!({"op":"undo", "revision":restored["state"]["revision"]}))?;
    assert_eq!(cleared["state"]["revision"], restored["state"]["revision"]);
    assert_eq!(cleared["state"]["canUndo"], false);
    assert_eq!(cleared["state"]["selections"], json!([]));
    assert_eq!(fs::read_to_string(artwork)?, VIEWPORT_CARD);
    assert_eq!(
        sample(&mut client, &restored["state"]["revision"])?["pixels"],
        parked["pixels"]
    );
    client.close()
}

#[test]
fn viewport_tap_drill_and_marquee_share_revision_scoped_selection() -> Result<()> {
    let film = viewport_film()?;
    let mut client = Client::open(film.path())?;

    let hover = viewport(&mut client, "hover", json!({"point":[102,43],"pixel":1}))?;
    assert_eq!(hover["hover"]["layers"], json!([1]));
    let first = viewport_tap(&mut client, 1, [35, 35], 0, false, false)?;
    assert_eq!(selected_layers(&first), [json!([0])]);
    let added = viewport_tap(&mut client, 2, [102, 43], 500, true, false)?;
    assert_eq!(selected_layers(&added), [json!([0]), json!([1])]);

    // The selected target only narrows the selection if the press stays a tap.
    let down = viewport(
        &mut client,
        "down",
        json!({
            "pointer":3,"point":[102,43],"time":1000,"pixel":1
        }),
    )?;
    assert_eq!(selected_layers(&down), [json!([0]), json!([1])]);
    let released = viewport(
        &mut client,
        "up",
        json!({
            "pointer":3,"point":[102,43],"time":1010,"travel":12
        }),
    )?;
    assert_eq!(selected_layers(&released), [json!([0]), json!([1])]);
    let revision = &released["revision"];
    let previous = client.run(json!({"op":"undo","revision":revision}))?;
    assert_eq!(selected_layers(&previous["state"]), [json!([0])]);
    client.run(json!({"op":"redo","revision":revision}))?;

    let group = viewport_tap(&mut client, 4, [102, 43], 1500, false, false)?;
    assert_eq!(selected_layers(&group), [json!([1])]);
    let drilled = viewport_tap(&mut client, 5, [102, 43], 1630, false, false)?;
    assert_eq!(selected_layers(&drilled), [json!([1, 0])]);
    let leaf = viewport_tap(&mut client, 6, [102, 43], 2100, false, true)?;
    assert_eq!(selected_layers(&leaf), [json!([1, 0, 0])]);

    viewport(
        &mut client,
        "down",
        json!({
            "pointer":7,"point":[5,5],"time":2600,"shift":true,"pixel":1
        }),
    )?;
    let live = viewport(
        &mut client,
        "move",
        json!({"pointer":7,"point":[59,58],"travel":70}),
    )?;
    assert_eq!(live["viewportGesture"]["kind"], "marquee");
    assert_eq!(selected_layers(&live), [json!([1, 0, 0]), json!([0])]);
    let shrunk = viewport(
        &mut client,
        "move",
        json!({"pointer":7,"point":[12,12],"travel":70}),
    )?;
    assert_eq!(selected_layers(&shrunk), [json!([1, 0, 0])]);
    viewport(
        &mut client,
        "move",
        json!({"pointer":7,"point":[59,58],"travel":70}),
    )?;
    let cancelled = viewport(&mut client, "cancel", json!({"pointer":7}))?;
    assert_eq!(selected_layers(&cancelled), [json!([1, 0, 0])]);
    assert_eq!(cancelled["marquee"], Value::Null);
    let revision = &cancelled["revision"];
    let previous = client.run(json!({"op":"undo","revision":revision}))?;
    assert_eq!(selected_layers(&previous["state"]), [json!([1, 0])]);
    client.run(json!({"op":"redo","revision":revision}))?;

    viewport(
        &mut client,
        "down",
        json!({"pointer":8,"point":[5,5],"time":3100,"pixel":1}),
    )?;
    let live = viewport(
        &mut client,
        "move",
        json!({"pointer":8,"point":[59,58],"travel":70}),
    )?;
    assert_eq!(selected_layers(&live), [json!([0])]);
    fs::write(
        film.path().join("card.xml"),
        VIEWPORT_CARD.replace("#ffba64", "#c75129"),
    )?;
    let reloaded = client.request(json!({"op":"reload","revision":live["revision"]}))?;
    let accepted = if reloaded["error"]["code"] == "staleRevision" {
        client.state()?
    } else {
        assert_eq!(reloaded["error"], Value::Null);
        reloaded["result"]["state"].clone()
    };
    assert_eq!(selected_layers(&accepted), [json!([1, 0, 0])]);
    assert_eq!(accepted["marquee"], Value::Null);
    assert_eq!(accepted["viewportGesture"], Value::Null);
    let late = viewport(
        &mut client,
        "up",
        json!({"pointer":8,"point":[59,58],"travel":70,"time":3200}),
    )?;
    assert_eq!(selected_layers(&late), [json!([1, 0, 0])]);
    client.close()
}

#[test]
fn viewport_moves_a_tiny_layer_with_one_undo_and_cancel_restores_it() -> Result<()> {
    let film = viewport_film()?;
    let mut client = Client::open(film.path())?;
    let card = film.path().join("card.xml");
    let points = json!([[214, 24], [224, 24], [234, 24]]);
    let ground = json!([16, 32, 48, 255]);
    let ink = json!([0, 255, 0, 255]);
    let render = |client: &mut Client, revision: &Value| {
        client.run(json!({ "op":"render", "revision":revision, "frame":0, "points":points }))
    };

    for (id, cancel) in [(1, true), (2, false)] {
        let down = viewport(
            &mut client,
            "down",
            json!({
                "pointer":id,"point":[214,24],"time":id * 500,"pixel":1
            }),
        )?;
        assert_eq!(selected_layers(&down), [json!([2])]);
        assert_eq!(down["viewportGesture"]["kind"], "pending");
        let revision = &down["revision"];
        let parked = render(&mut client, revision)?;
        assert_eq!(parked["pixels"], json!([ink, ground, ground]));
        let moved = viewport(
            &mut client,
            "move",
            json!({"pointer":id,"point":[224,24],"travel":10}),
        )?;
        assert_eq!(moved["transform"]["kind"], "move");
        assert_eq!(moved["dirty"], false);
        assert_eq!(moved["revision"], *revision);
        assert_eq!(moved["canUndo"], false);
        assert_eq!(fs::read_to_string(&card)?, VIEWPORT_CARD);
        let preview = json!({
            "op":"transformPreview", "revision":revision, "frame":0, "points":points,
            "gesture":moved["transform"]["gesture"], "sequence":moved["transform"]["sequence"]
        });
        let live = client.run(preview.clone())?;
        assert_eq!(live["pixels"], json!([ground, ink, ground]));
        assert_eq!(live["trace"]["worker"], parked["trace"]["worker"]);
        assert_eq!(render(&mut client, revision)?["pixels"], parked["pixels"]);

        if cancel {
            let state = viewport(&mut client, "cancel", json!({"pointer":id}))?;
            assert_eq!(state["dirty"], false);
            assert_eq!(state["canUndo"], false);
            assert_eq!(state["selections"], json!([]));
            assert_eq!(state["revision"], *revision);
            assert_eq!(client.request(preview)?["error"]["code"], "noPreview");
            assert_eq!(render(&mut client, revision)?["pixels"], parked["pixels"]);
            assert_eq!(fs::read_to_string(&card)?, VIEWPORT_CARD);
        } else {
            let state = viewport(
                &mut client,
                "up",
                json!({
                    "pointer":id,"point":[234,24],"travel":20,"time":id * 500 + 30
                }),
            )?;
            assert_eq!(state["transform"], Value::Null);
            assert_eq!(state["dirty"], false);
            assert_eq!(state["canUndo"], true);
            assert_eq!(state["revision"], revision.as_u64().unwrap() + 1);
            let accepted = render(&mut client, &state["revision"])?;
            assert_eq!(accepted["pixels"], json!([ground, ground, ink]));
            assert_eq!(accepted["trace"]["worker"], parked["trace"]["worker"]);
            assert_eq!(client.request(preview)?["error"]["code"], "staleRevision");
            assert_eq!(
                fs::read_to_string(&card)?,
                VIEWPORT_CARD.replace("210 20", "230 20")
            );
            let undo = client.run(json!({"op":"undo","revision":state["revision"]}))?;
            assert_eq!(undo["state"]["canUndo"], false);
            assert_eq!(undo["state"]["selections"], json!([]));
            assert_eq!(fs::read_to_string(&card)?, VIEWPORT_CARD);
        }
    }

    // A direct transform command can end the same edit. The viewport is free
    // to accept a new press once the transaction is closed.
    viewport(
        &mut client,
        "down",
        json!({"pointer":3,"point":[214,24],"pixel":1,"time":1500}),
    )?;
    let active = viewport(
        &mut client,
        "move",
        json!({"pointer":3,"point":[224,24],"travel":10}),
    )?;
    let ended = client.run(json!({"op":"finishTransform","revision":active["revision"]}))?;
    assert_eq!(ended["state"]["viewportGesture"], Value::Null);
    assert_eq!(ended["change"]["fromRevision"], active["revision"]);
    assert_eq!(selected_layers(&ended["state"]), [json!([2])]);
    let undone = client.run(json!({"op":"undo","revision":ended["state"]["revision"]}))?;
    assert!(selected_layers(&undone["state"]).is_empty());
    let redone = client.run(json!({"op":"redo","revision":undone["state"]["revision"]}))?;
    assert_eq!(selected_layers(&redone["state"]), [json!([2])]);
    let next = viewport_tap(&mut client, 4, [35, 35], 2000, false, false)?;
    assert_eq!(selected_layers(&next), [json!([0])]);
    client.close()
}

#[test]
fn editor_cli_edits_cjk_copy_with_a_private_picture_and_one_undo() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let artwork = folder.path().join("card.xml");
    let original = r##"<sequence background="#102030">
  <!-- Keep these source bytes throughout the gesture. -->
  <text name="Title" position="40 32" rotation="12" span="0 6" font="ime.ttf" size="32" width="220" fill="#ffffff"><copy>OLD &amp; TEXT</copy></text>
  <text name="Structured" position="20 85" font="ime.ttf" size="24" width="200" fill="#ffffff"><copy><span id="word">Word</span></copy></text>
  <text name="Measured" position="20 120" font="ime.ttf" size="24" width="200" fill="#ffffff"><copy>A</copy></text>
  <rect name="Badge" position="6 0" width="8" height="8" fill="#ff0000"><text-anchor target="Measured" point="last-line-right-baseline"/></rect>
</sequence>
"##;
    fs::write(&artwork, original)?;
    fs::write(
        folder.path().join("composition.timeline"),
        "composition fps 24/1 size 320x180\n[0,12) V1 card\n",
    )?;
    let font = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/fonts/N4Ime.generated.ttf");
    fs::copy(&font, folder.path().join("ime.ttf"))
        .context("generate the IME witness font with just fixtures")?;
    let mut cli = Client::open(folder.path())?;
    let state = cli.state()?;
    let revision = state["revision"].clone();
    let layer = |index| json!({"occurrence":"V1:card@0","layers":[index]});
    for (index, frame, state, canvas_editable) in [
        (0, 0, "written", true),
        (0, 8, "written", false),
        (1, 0, "held", false),
    ] {
        let properties = cli.run(
            json!({"op":"properties","revision":revision,"frame":frame,"layer":layer(index)}),
        )?;
        let copy = properties["layers"][0]["properties"]
            .as_array()
            .unwrap()
            .iter()
            .find(|property| property["name"] == "copy")
            .unwrap();
        assert_eq!(copy["state"], state);
        assert_eq!(
            copy["canvasEditable"].as_bool().unwrap_or(false),
            canvas_editable
        );
    }
    let begin =
        |index| json!({"op":"beginTextEdit","frame":0,"revision":revision,"layer":layer(index)});
    let rejected = json!({
        "kind":"rejection",
        "code":"unsupportedCanvasText",
        "message":"Text with named spans can’t be edited on the canvas yet.",
    });
    let held = cli.run(begin(1))?;
    assert_eq!(held["feedback"], rejected);
    assert_eq!(held["state"]["selection"], state["selection"]);
    assert!(held["change"].is_null());

    for (pointer, time) in [(1, 100), (2, 200)] {
        let point = [45, 96];
        viewport(
            &mut cli,
            "down",
            json!({"pointer":pointer,"point":point,"time":time,"pixel":1}),
        )?;
        let up = cli.run(
            json!({"op":"viewportInput","revision":revision,"frame":0,"phase":"up",
            "pointer":pointer,"point":point,"time":time + 10,"travel":0}),
        )?;
        if pointer == 1 {
            assert!(up.get("feedback").is_none());
        } else {
            assert_eq!(up["feedback"], rejected);
            assert_eq!(up["state"]["revision"], revision);
            assert_eq!(selected_layers(&up["state"]), [json!([1])]);
            assert_eq!(up["state"]["canUndo"], true);
            assert!(up["state"].get("textEdit").is_none());
            assert!(up["change"].is_null());
        }
    }
    assert!(cli.state()?.get("feedback").is_none());
    assert_eq!(fs::read_to_string(&artwork)?, original);
    for (pointer, time) in [(3, 600), (4, 700)] {
        let point = [46, 45];
        viewport(
            &mut cli,
            "down",
            json!({"pointer":pointer,"point":point,"time":time,"pixel":1,"skipTextEdit":true}),
        )?;
        let up = cli.run(json!({
            "op":"viewportInput","revision":revision,"frame":0,"phase":"up",
            "pointer":pointer,"point":point,"time":time + 10,"travel":0,
        }))?;
        assert_eq!(selected_layers(&up["state"]), [json!([0])]);
        assert!(up["state"].get("textEdit").is_none());
        assert!(up.get("feedback").is_none());
    }
    let points: Vec<_> = (35..75)
        .step_by(5)
        .flat_map(|y| (40..120).step_by(10).map(move |x| [x, y]))
        .collect();
    let accepted = cli.run(json!({"op":"render","revision":revision,"frame":0,"points":points}))?;
    let structured = json!({"kind":"layer","occurrence":"V1:card@0","layers":[1]});
    cli.run(json!({"op":"select","revision":revision,"target":structured}))?;
    let active = cli.run(begin(0))?;
    assert_eq!(active["state"]["textEdit"]["selectedText"], "OLD & TEXT");
    assert_eq!(selected_layers(&active["state"]), [json!([0])]);
    let session = active["state"]["textEdit"]["session"].clone();
    let caret = &active["state"]["textEdit"]["caret"];
    assert_ne!(
        caret[0][0], caret[1][0],
        "the caret follows the rotated title"
    );
    let tap = |click_count| {
        json!({"op":"textEditPoint","revision":revision,"session":session,
            "point":[46.,45.],"clickCount":click_count})
    };
    assert_eq!(cli.run(tap(1))?["state"]["textEdit"]["selectedText"], "");
    assert_eq!(cli.run(tap(2))?["state"]["textEdit"]["selectedText"], "OLD");
    assert_eq!(
        cli.run(tap(3))?["state"]["textEdit"]["selectedText"],
        "OLD & TEXT"
    );
    assert_eq!(
        cli.run(tap(4))?["state"]["textEdit"]["selectedText"],
        "OLD & TEXT"
    );
    let action = |action| json!({"op":"textEditInput","revision":revision,"session":session,"action":action});
    cli.run(action(json!({"kind":"selectAll"})))?;
    cli.run(action(json!({"kind":"compositionStart"})))?;
    let preedit = cli.run(action(json!({"kind":"compositionUpdate","text":"한글"})))?;
    let text_edit = &preedit["state"]["textEdit"];
    assert_eq!(text_edit["text"], "OLD & TEXT");
    assert_eq!(text_edit["composing"], true);
    assert!(!text_edit["preedit"].as_array().unwrap().is_empty());
    let draft = cli.run(json!({
        "op":"editorPreview","revision":revision,"frame":0,"gesture":session,
        "sequence":text_edit["sequence"],"points":points,
    }))?;
    assert_ne!(draft["pixels"], accepted["pixels"]);
    let during = cli.run(json!({"op":"render","revision":revision,"frame":0,"points":points}))?;
    assert_eq!(
        during["pixels"], accepted["pixels"],
        "accepted render saw tentative copy"
    );
    assert_eq!(fs::read_to_string(&artwork)?, original);
    assert_eq!(preedit["state"]["canUndo"], active["state"]["canUndo"]);
    let canceled = cli.run(action(json!({"kind":"compositionCancel"})))?;
    assert_eq!(canceled["state"]["textEdit"]["selectedText"], "OLD & TEXT");

    cli.run(action(json!({"kind":"compositionStart"})))?;
    cli.run(action(json!({"kind":"compositionUpdate","text":"にほん"})))?;
    let converted = cli.run(action(json!({"kind":"compositionCommit","text":"日本"})))?;
    assert_eq!(converted["state"]["textEdit"]["text"], "日本");
    let duplicate = cli.run(action(json!({"kind":"compositionCommit","text":"日本"})))?;
    assert_eq!(duplicate["state"]["textEdit"]["text"], "日本");
    cli.run(action(json!({"kind":"insert","text":"。"})))?;
    assert_eq!(fs::read_to_string(&artwork)?, original);
    let committed = cli
        .run(json!({"op":"finishTextEdit","revision":revision,"session":session,"commit":true}))?;
    assert!(committed["state"]["textEdit"].is_null());
    assert_eq!(committed["state"]["canUndo"], true);
    assert_eq!(
        fs::read_to_string(&artwork)?,
        original.replace("OLD &amp; TEXT", "日本。")
    );
    let undone = cli.run(json!({"op":"undo","revision":committed["state"]["revision"]}))?;
    assert_eq!(undone["state"]["selection"], structured);
    assert_eq!(undone["state"]["canUndo"], active["state"]["canUndo"]);
    assert_eq!(fs::read_to_string(&artwork)?, original);
    let redone = cli.run(json!({"op":"redo","revision":undone["state"]["revision"]}))?;
    assert_eq!(redone["state"]["selections"], active["state"]["selections"]);
    let undone = cli.run(json!({"op":"undo","revision":redone["state"]["revision"]}))?;

    let revision = &undone["state"]["revision"];
    let badge =
        cli.run(json!({"op":"layerGeometry","revision":revision,"frame":0,"layer":layer(3)}))?;
    let bounds = badge["compositionQuad"].as_array().context("badge quad")?;
    let x = bounds[0][0].as_f64().context("badge x")? as u32 + 3;
    let y = bounds[0][1].as_f64().context("badge y")? as u32 + 3;
    let points = [[x, y]];
    let accepted = cli.run(json!({"op":"render","revision":revision,"frame":0,"points":points}))?;
    assert_eq!(accepted["pixels"][0], json!([255, 0, 0, 255]));
    let edit =
        cli.run(json!({"op":"beginTextEdit","revision":revision,"frame":0,"layer":layer(2)}))?;
    let session = &edit["state"]["textEdit"]["session"];
    let draft = cli.run(
        json!({"op":"textEditInput","revision":revision,"session":session,
        "action":{"kind":"insert","text":"한글日本"}}),
    )?;
    let preview = cli.run(
        json!({"op":"editorPreview","revision":revision,"frame":0,"gesture":session,
        "sequence":draft["state"]["textEdit"]["sequence"],"points":points}),
    )?;
    assert_ne!(
        preview["pixels"], accepted["pixels"],
        "the attached badge follows the draft"
    );
    assert_eq!(fs::read_to_string(&artwork)?, original);

    let outside = original.replace("<copy>A</copy>", "<copy>OUTSIDE</copy>");
    fs::write(&artwork, &outside)?;
    let mut latest = cli.state()?;
    for _ in 0..80 {
        if latest["revision"] != *revision {
            break;
        }
        thread::sleep(Duration::from_millis(25));
        latest = cli.state()?;
    }
    assert_eq!(latest["textEdit"]["detached"], true);
    assert_eq!(
        latest["textEdit"]["text"], "한글日本",
        "the conflicting draft can be recovered"
    );
    let finish = |commit| json!({"op":"finishTextEdit","revision":latest["revision"],"session":session,"commit":commit});
    assert_eq!(cli.request(finish(true))?["error"]["code"], "outsideChange");
    cli.run(finish(false))?;
    assert_eq!(fs::read_to_string(&artwork)?, outside);
    cli.close()
}
