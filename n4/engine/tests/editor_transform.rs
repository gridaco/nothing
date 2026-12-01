#![cfg(feature = "host-audio")]
//! Moving, turning and scaling a layer by its handles, and what that writes.

use anyhow::{Context, Result};
use n4_engine::Frame;
use n4_engine::editor::{
    EditorCommand, EditorSession, HandleKind, LayerRef, Saving, Target, hud::View,
};
use serde_json::{Value, json};
use std::{fs, path::Path};

const INDEX: &str = "composition fps 24/1 size 320x180\n[0,24) V1 card\n";

const CARD: &str = r##"<sequence background="#102030">
  <!-- The plate is the layer most tests hold. -->
  <rect name="Plate"  position="40 30" width="80" height="40" fill="#ffba64"/>
  <g name="Scaled group" position="200 40" scale="2 1" rotation="30">
    <rect name="Child" position="10 10" pivot="10 5" rotation="20" width="20" height="10" fill="#ffffff"/>
  </g>
  <rect name="Keyed" position="10 150" width="20" height="10" fill="#ff0000">
    <animate attributeName="translate-x"><key frame="0" value="0"/><key frame="10" value="20"/></animate>
  </rect>
  <rect name="Posed" position="300 170" width="10" height="5" fill="#00ff00">
    <motion><key frame="0" x="0" y="0"/><key frame="10" x="4" y="0"/></motion>
  </rect>
</sequence>
"##;

const PLATE: [u8; 3] = [0xff, 0xba, 0x64];
const GROUND: [u8; 3] = [0x10, 0x20, 0x30];

struct Film {
    folder: tempfile::TempDir,
    card: std::path::PathBuf,
    session: EditorSession,
}

fn film() -> Result<Film> {
    film_saving(Saving::Auto)
}

fn film_saving(saving: Saving) -> Result<Film> {
    let folder = tempfile::tempdir()?;
    fs::write(folder.path().join("composition.timeline"), INDEX)?;
    let card = folder.path().join("card.xml");
    fs::write(&card, CARD)?;
    let session = EditorSession::open_saving(folder.path(), saving)?;
    Ok(Film {
        folder,
        card,
        session,
    })
}

fn layer(layers: &[usize]) -> LayerRef {
    LayerRef {
        occurrence: "V1:card@0".into(),
        layers: layers.to_vec(),
    }
}

impl Film {
    fn revision(&self) -> u64 {
        self.session.state().revision
    }

    fn begin(&mut self, point: [f64; 2], pixel: Option<f64>) -> Result<Value> {
        Ok(self.session.dispatch(EditorCommand::BeginTransform {
            revision: self.revision(),
            frame: 0,
            point,
            pixel,
        })?)
    }

    fn update(&mut self, point: [f64; 2], constrain: bool) -> Result<Value> {
        Ok(self.session.dispatch(EditorCommand::UpdateTransform {
            revision: self.revision(),
            point,
            constrain,
        })?)
    }

    fn finish(&mut self) -> Result<Value> {
        Ok(self.session.dispatch(EditorCommand::FinishTransform {
            revision: self.revision(),
        })?)
    }

    fn preview(&mut self) -> Result<Frame> {
        let revision = self.revision();
        let held = self
            .session
            .state()
            .transform
            .context("no held transform")?;
        self.session.dispatch(EditorCommand::TransformPreview {
            revision,
            frame: 0,
            gesture: held.gesture,
            sequence: held.sequence,
            points: Vec::new(),
        })?;
        let (sequence, picture) = self
            .session
            .take_transform_preview(revision, 0, held.gesture, held.sequence - 1)
            .context("no rendered transform")??;
        assert_eq!(sequence, held.sequence);
        Ok(picture)
    }

    fn handle(&mut self, point: [f64; 2], pixel: Option<f64>) -> Result<Value> {
        let reply = self.session.dispatch(EditorCommand::HandleAt {
            revision: self.revision(),
            frame: 0,
            point,
            pixel,
        })?;
        Ok(reply["handle"].clone())
    }

    fn rows(&mut self, layers: &[usize]) -> Result<[[f64; 3]; 2]> {
        let geometry = self.session.dispatch(EditorCommand::LayerGeometry {
            revision: self.revision(),
            frame: 0,
            layer: layer(layers),
        })?;
        Ok(serde_json::from_value(
            geometry["localToComposition"].clone(),
        )?)
    }

    /// The colour of the picture at a pixel.
    fn colour(&mut self, x: usize, y: usize) -> Result<[u8; 3]> {
        let frame = self.session.render(self.revision(), 0)?;
        Ok(colour(&frame, x, y))
    }

    /// The text the working edit holds for the card, by saving it.
    fn saved(&mut self) -> Result<String> {
        self.session.dispatch(EditorCommand::Save {
            revision: self.revision(),
        })?;
        Ok(fs::read_to_string(&self.card)?)
    }
}

fn colour(frame: &Frame, x: usize, y: usize) -> [u8; 3] {
    let at = (y * frame.size[0] as usize + x) * 4;
    frame.rgba[at..at + 3].try_into().unwrap()
}

/// A position is carried to the painter in single precision.
#[track_caller]
fn near(rows: [[f64; 3]; 2], wanted: [[f64; 3]; 2]) {
    for (got, want) in rows.iter().flatten().zip(wanted.iter().flatten()) {
        assert!((got - want).abs() < 1e-5, "{rows:?} != {wanted:?}");
    }
}

fn after(edit: [[f64; 3]; 2], first: [[f64; 3]; 2]) -> [[f64; 3]; 2] {
    let row = |r: [f64; 3]| {
        [
            r[0] * first[0][0] + r[1] * first[1][0],
            r[0] * first[0][1] + r[1] * first[1][1],
            r[0] * first[0][2] + r[1] * first[1][2] + r[2],
        ]
    };
    [row(edit[0]), row(edit[1])]
}

#[test]
fn a_drag_moves_a_layer_and_writes_only_its_position() -> Result<()> {
    let mut film = film()?;
    assert_eq!(film.colour(60, 50)?, PLATE);
    let revision = film.revision();
    let baseline = film.session.render(revision, 0)?;
    // Pressing on a layer that is not selected selects it and holds it.
    let held = film.begin([60., 50.], Some(1.))?;
    assert_eq!(held["selection"]["layers"], json!([0]));
    assert_eq!(held["transform"]["kind"], "move");
    assert_eq!(held["transform"]["from"], json!([60., 50.]));
    // Other edits wait for the gesture.
    let error = film
        .session
        .dispatch(EditorCommand::Undo {
            revision: film.revision(),
        })
        .unwrap_err();
    assert_eq!(error.code, "gestureActive");

    let step = film.update([72.4, 61.], false)?;
    assert_eq!(step["state"]["selection"]["layers"], json!([0]));
    assert_eq!(step["state"]["revision"], revision);
    assert_eq!(step["change"], Value::Null);
    let values = json!([{"layer": layer(&[0]), "values": {"position": [52.4, 41.]}}]);
    assert_eq!(step["state"]["transform"]["previewValues"], values);
    near(film.rows(&[0])?, [[1., 0., 52.4], [0., 1., 41.]]);
    let preview = film.preview()?;
    assert_eq!(preview.trace.worker, baseline.trace.worker);
    assert_eq!(colour(&preview, 45, 35), GROUND);
    assert_eq!(colour(&preview, 125, 75), PLATE);
    assert_eq!(film.colour(45, 35)?, PLATE);
    assert_eq!(film.colour(125, 75)?, GROUND);
    // With the constraint the move keeps to its longer axis.
    film.update([72.4, 61.], true)?;
    near(film.rows(&[0])?, [[1., 0., 52.4], [0., 1., 30.]]);
    film.update([72.4, 61.], false)?;
    let done = film.finish()?;
    assert_eq!(done["state"]["transform"], Value::Null);
    assert_eq!(done["transformValues"], values);
    assert_eq!(done["state"]["canUndo"], true);
    assert_eq!(done["state"]["dirty"], false);
    assert_eq!(done["change"]["fromRevision"], revision);
    assert_eq!(film.revision(), revision + 1);
    // The pointer is still over the layer it let go of, where a press would move it again.
    assert_eq!(done["state"]["handle"]["kind"], "move");
    // The gesture is written when it is let go, and the file differs by that one value.
    assert_eq!(
        fs::read_to_string(&film.card)?,
        CARD.replace(r#"position="40 30""#, r#"position="52.4 41""#)
    );
    assert_eq!(
        film.saved()?,
        CARD.replace(r#"position="40 30""#, r#"position="52.4 41""#)
    );
    let accepted = film.session.render(film.revision(), 0)?;
    let mut fresh = EditorSession::open(film.folder.path())?;
    assert_eq!(accepted.trace.worker, baseline.trace.worker);
    assert!(
        accepted.rgba == preview.rgba,
        "the tentative render differs from commit"
    );
    assert!(
        accepted.rgba == fresh.render(0, 0)?.rgba,
        "the committed render differs from a fresh open"
    );

    // One gesture is one step of history.
    film.session.dispatch(EditorCommand::Undo {
        revision: film.revision(),
    })?;
    assert_eq!(film.colour(60, 50)?, PLATE);
    assert_eq!(film.session.state().can_undo, false);
    assert!(film.session.state().selections.is_empty());
    assert_eq!(film.saved()?, CARD);
    let revision = film.revision();
    let undone = film.session.render(revision, 0)?;
    assert_eq!(undone.trace.worker, baseline.trace.worker);
    assert!(
        undone.rgba == baseline.rgba,
        "undo did not restore the picture"
    );

    // A drag that returns to where it began records only its new selection.
    film.begin([60., 50.], Some(1.))?;
    film.update([90., 90.], false)?;
    let back = film.update([60., 50.], false)?;
    assert!(back["state"]["transform"].get("previewValues").is_none());
    let done = film.finish()?;
    assert_eq!(done["state"]["selection"]["layers"], json!([0]));
    assert_eq!(done["state"]["canUndo"], true);
    assert_eq!(done["state"]["dirty"], false);
    assert_eq!(done["change"], Value::Null);
    assert!(done.get("transformValues").is_none());
    assert_eq!(film.revision(), revision);
    let undo = film.session.dispatch(EditorCommand::Undo { revision })?;
    assert_eq!(undo["change"], Value::Null);
    assert_eq!(film.revision(), revision);
    assert_eq!(film.session.state().can_undo, false);
    assert!(film.session.state().selections.is_empty());

    // A cancelled drag puts the layer back.
    film.begin([60., 50.], Some(1.))?;
    film.update([10., 10.], false)?;
    assert_eq!(colour(&film.preview()?, 60, 50), GROUND);
    film.session.dispatch(EditorCommand::CancelTransform {
        revision: film.revision(),
    })?;
    assert_eq!(film.colour(60, 50)?, PLATE);
    assert_eq!(film.revision(), revision);
    assert_eq!(film.session.state().dirty, false);
    assert_eq!(film.session.state().can_undo, false);
    assert!(film.session.state().selections.is_empty());
    Ok(())
}

#[test]
fn an_anchored_label_moves_its_follower_and_rejects_fractional_layout() -> Result<()> {
    let folder = tempfile::tempdir()?;
    fs::write(folder.path().join("composition.timeline"), INDEX)?;
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/fonts/N4GridSans.generated.ttf"),
        folder.path().join("fixture.ttf"),
    )?;
    let card = folder.path().join("card.xml");
    let source = r##"<sequence background="#102030">
  <text name="Anchor" position="48 48" font="fixture.ttf" width="150" size="24" fill="#ffba64">
    <copy>VENUE</copy>
  </text>
  <transform-group position="12 -8">
    <text-anchor target="Anchor" point="last-line-right-baseline"/>
    <rect width="8" height="8" fill="#00ff00"/>
  </transform-group>
</sequence>
"##;
    fs::write(&card, source)?;
    let session = EditorSession::open(folder.path())?;
    let mut film = Film {
        folder,
        card,
        session,
    };
    let selected = film.session.dispatch(EditorCommand::Select {
        revision: 0,
        target: Some(Target::Layer { layer: layer(&[0]) }),
        targets: None,
    })?;
    let quad: [[f64; 2]; 4] = serde_json::from_value(selected["hud"]["compositionQuad"].clone())?;
    let press = [
        quad[0][0].midpoint(quad[2][0]),
        quad[0][1].midpoint(quad[2][1]),
    ];
    let follower_pixel = |frame: &Frame| -> Result<[usize; 2]> {
        let index = frame
            .rgba
            .chunks_exact(4)
            .position(|rgba| rgba == [0, 255, 0, 255])
            .context("no solid follower pixel")?;
        let width = frame.size[0] as usize;
        Ok([index % width, index / width])
    };
    let baseline = film.session.render(0, 0)?;
    let [x, y] = follower_pixel(&baseline)?;
    let held = film.begin(press, None)?;
    assert_eq!(held["transform"]["kind"], "move");
    let moved = [press[0] + 24., press[1]];
    film.update(moved, false)?;
    let preview = film.preview()?;
    assert_eq!(follower_pixel(&preview)?, [x + 24, y]);
    assert_eq!(preview.trace.worker, baseline.trace.worker);
    assert_eq!(fs::read_to_string(&film.card)?, source);
    film.finish()?;
    let updated = film.session.render(1, 0)?;
    let mut fresh = EditorSession::open(film.folder.path())?;
    assert_eq!(updated.trace.worker, baseline.trace.worker);
    assert!(
        updated.rgba == preview.rgba,
        "the follower shifted on commit"
    );
    assert!(
        updated.rgba == fresh.render(0, 0)?.rgba,
        "the follower shifted after reopening the film"
    );
    let saved = source.replace("48 48", "72 48");
    assert_eq!(fs::read_to_string(&film.card)?, saved);

    film.begin(moved, None)?;
    let error = film.update([moved[0] + 0.5, moved[1]], false).unwrap_err();
    assert!(
        format!("{error:#}").contains("needs a fixed local layout"),
        "{error:#}"
    );
    film.session
        .dispatch(EditorCommand::CancelTransform { revision: 1 })?;
    let error = film
        .session
        .dispatch(EditorCommand::NudgeSelection {
            revision: 1,
            frame: 0,
            delta: [0.5, 0.],
        })
        .unwrap_err();
    assert!(
        error.message.contains("needs a fixed local layout"),
        "{error:?}"
    );
    assert_eq!(film.revision(), 1);
    assert!(film.session.render(1, 0)?.rgba == updated.rgba);
    assert_eq!(fs::read_to_string(&film.card)?, saved);
    Ok(())
}

#[test]
fn the_pointer_holds_a_side_a_corner_the_layer_or_a_turn() -> Result<()> {
    let mut film = film()?;
    // Nothing is selected, so there is nothing to hold.
    assert_eq!(film.handle([120., 70.], Some(1.))?, Value::Null);
    film.begin([60., 50.], Some(1.))?;
    film.finish()?;
    // The plate is 80 by 40 with its corner at 40, 30. Its box is a pixel wider
    // on every side, for the soft edge the painter gives it.
    let kind = |handle: &Value| (handle["kind"].clone(), handle["edge"].clone());
    let corner = film.handle([121., 71.], Some(1.))?;
    assert_eq!(kind(&corner), (json!("scale"), json!([1, 1])));
    // A corner is pulled along the diagonal of the layer's axes, whatever the shape of its box.
    assert_eq!(corner["angle"], 45.);
    assert_eq!(
        kind(&film.handle([120., 50.], Some(1.))?),
        (json!("scale"), json!([1, 0]))
    );
    assert_eq!(
        kind(&film.handle([80., 29.], Some(1.))?),
        (json!("scale"), json!([0, -1]))
    );
    assert_eq!(
        kind(&film.handle([80., 50.], Some(1.))?),
        (json!("move"), json!([0, 0]))
    );
    // Just outside a corner the pointer turns the layer.
    assert_eq!(
        kind(&film.handle([132., 82.], Some(1.))?),
        (json!("rotate"), json!([1, 1]))
    );
    assert_eq!(film.handle([160., 110.], Some(1.))?, Value::Null);
    // Zoomed in four times, a screen pixel is a quarter of a picture pixel and the reach shrinks with it.
    assert_eq!(film.handle([132., 82.], Some(0.25))?, Value::Null);
    assert_eq!(
        kind(&film.handle([121., 71.], Some(0.25))?),
        (json!("scale"), json!([1, 1]))
    );

    // The outline carries a square on each corner of the box.
    let view = View {
        scale: 2.,
        origin: [0.; 2],
        size: [640, 360],
        density: 2.,
    };
    let tile = film.session.render_hud(0, Some(&view))?.unwrap();
    let lit = |x: u32, y: u32| {
        let at = (((y - tile.origin[1]) * tile.size[0] + x - tile.origin[0]) * 4) as usize;
        tile.rgba[at..at + 4].to_vec()
    };
    for corner in [[78, 58], [242, 58], [242, 142], [78, 142]] {
        assert_eq!(lit(corner[0], corner[1]), [255; 4]);
        // A square is sixteen device pixels on a dense display, with a blue border.
        assert_eq!(lit(corner[0] + 7, corner[1] - 7), [37, 99, 235, 255]);
        assert_eq!(lit(corner[0] + 5, corner[1] - 5), [255; 4]);
        assert_eq!(lit(corner[0] + 8, corner[1] - 7), [0; 4]);
    }

    // A layer whose place is keyed is held like any other, and a move keys
    // its place at the playhead.
    let keyed = film.begin([15., 155.], Some(1.))?;
    assert_eq!(keyed["selection"]["layers"], json!([2]));
    assert_eq!(keyed["transform"]["kind"], "move");
    film.update([20., 155.], false)?;
    let preview = film.preview()?;
    film.finish()?;
    assert!(film.session.render(film.revision(), 0)?.rgba == preview.rgba);
    assert_eq!(
        film.saved()?,
        CARD.replace(
            r#"<key frame="0" value="0"/><key frame="10" value="20"/>"#,
            r#"<key frame="0" value="5"/><key frame="10" value="20"/>"#
        )
    );
    // One keyed by grouped poses is selected and cannot be held.
    let posed = film.begin([305., 172.], Some(1.))?;
    assert_eq!(posed["selection"]["layers"], json!([3]));
    assert_eq!(posed["transform"], Value::Null);
    assert_eq!(film.handle([305., 172.], Some(1.))?, Value::Null);
    let error = film
        .session
        .dispatch(EditorCommand::TransformLayer {
            revision: film.revision(),
            frame: 0,
            layer: layer(&[3]),
            matrix: [[1., 0., 5.], [0., 1., 0.]],
        })
        .unwrap_err();
    assert_eq!(error.code, "notTransformable");
    Ok(())
}

#[test]
fn zoomed_out_knobs_disappear_in_logical_pixels_and_the_layer_still_moves() -> Result<()> {
    let mut film = film()?;
    film.begin([80., 50.], Some(1.))?;
    film.finish()?;

    let view = View {
        scale: 0.4,
        origin: [0.; 2],
        size: [320, 180],
        density: 2.,
    };
    let knobs = |view: View| -> Result<bool> {
        let tile = film.session.render_hud(0, Some(&view))?.unwrap();
        // Read the corner itself. The meter's white text is also in the tile.
        let [x, y] = [39., 29.].map(|v| (v * view.scale).floor() as u32);
        let at = 4 * ((y - tile.origin[1]) * tile.size[0] + x - tile.origin[0]) as usize;
        Ok(tile.rgba[at..at + 4] == [255; 4])
    };
    // The plate is wide enough in device pixels, but too short in pointer
    // pixels until the view zooms in again.
    assert!(!knobs(view)?);
    assert!(knobs(View { scale: 1., ..view })?);
    assert_eq!(film.handle([123., 73.], Some(5.))?, Value::Null);
    let near = film.handle([123., 73.], Some(2.))?;
    assert_eq!(near["kind"], "scale");
    assert_eq!(near["edge"], json!([1, 1]));
    let held = film.begin([80., 50.], Some(5.))?;
    assert_eq!(held["transform"]["kind"], "move");
    film.finish()?;
    assert_eq!(film.saved()?, CARD);
    Ok(())
}

#[test]
fn a_turn_and_a_scale_write_the_values_they_change() -> Result<()> {
    let mut film = film()?;
    film.begin([60., 50.], Some(1.))?;
    film.finish()?;
    // Turn by the corner. The plate has no pivot, so it turns about its own origin at 40, 30.
    let held = film.begin([132., 82.], Some(1.))?;
    assert_eq!(held["transform"]["kind"], "rotate");
    assert_eq!(held["transform"]["center"], json!([40., 30.]));
    // From the heading of 132, 82 to straight down is a turn of about 60.5 degrees.
    film.update([40., 130.], false)?;
    film.finish()?;
    let text = film.saved()?;
    assert_eq!(
        text,
        CARD.replace(
            r##"height="40" fill="#ffba64"/>"##,
            r##"height="40" fill="#ffba64" rotation="60.52"/>"##
        )
    );
    // Held to a fifteenth, the next turn ends on one. Its position does not move.
    film.begin([60., 150.], Some(2.))?;
    let held = film.session.state().transform.unwrap();
    assert_eq!((held.kind, held.edge), (HandleKind::Rotate, [1, 1]));
    assert_eq!(held.rotation_start, Some(60.52));
    film.update([-17.4, 111.9], true)?;
    film.finish()?;
    assert_eq!(
        film.saved()?,
        text.replace(r#"rotation="60.52""#, r#"rotation="105""#)
    );
    film.session.dispatch(EditorCommand::Undo {
        revision: film.revision(),
    })?;
    film.session.dispatch(EditorCommand::Undo {
        revision: film.revision(),
    })?;
    assert_eq!(film.saved()?, CARD);

    // Pull the right side out to twice the width. The left side stays.
    let held = film.begin([120., 50.], Some(1.))?;
    assert_eq!(held["transform"]["edge"], json!([1, 0]));
    // The left side of the box, a pixel outside the plate, is what stays.
    assert_eq!(held["transform"]["anchor"], json!([-1., 20.]));
    film.update([202., 55.], false)?;
    near(film.rows(&[0])?, [[2., 0., 41.], [0., 1., 30.]]);
    // Pulled through the left side, the plate is mirrored about that side.
    film.update([-3., 50.], false)?;
    near(film.rows(&[0])?, [[-0.5, 0., 38.5], [0., 1., 30.]]);
    let preview = film.preview()?;
    assert_eq!(colour(&preview, 30, 50), PLATE);
    assert_eq!(colour(&preview, 50, 50), GROUND);
    film.finish()?;
    assert!(film.session.render(film.revision(), 0)?.rgba == preview.rgba);
    assert_eq!(
        film.saved()?,
        CARD.replace(r#"position="40 30""#, r#"position="38.5 30""#)
            .replace(
                r##"height="40" fill="#ffba64"/>"##,
                r##"height="40" fill="#ffba64" scale="-0.5 1"/>"##
            )
    );
    film.session.dispatch(EditorCommand::Undo {
        revision: film.revision(),
    })?;

    // A corner held to its shape scales both axes alike, about the opposite corner.
    film.begin([120., 70.], Some(1.))?;
    film.update([161., 75.], true)?;
    near(film.rows(&[0])?, [[1.5, 0., 40.5], [0., 1.5, 30.5]]);
    film.finish()?;
    assert!(film.saved()?.contains(r#"scale="1.5"/>"#));
    Ok(())
}

#[test]
fn a_rotation_batch_counts_changed_poses_and_commits_the_terminal_orientation() -> Result<()> {
    let mut film = film()?;
    film.begin([60., 50.], Some(1.))?;
    film.finish()?;
    let pivot = [40., 30.];
    let from = [132., 82.];
    let point = |degrees: f64| {
        let [dx, dy] = [from[0] - pivot[0], from[1] - pivot[1]];
        let (sin, cos) = degrees.to_radians().sin_cos();
        [
            pivot[0] + cos * dx - sin * dy,
            pivot[1] + sin * dx + cos * dy,
        ]
    };
    let mut input = |fields: Value| -> Result<Value> {
        let mut request = json!({
            "op":"viewportInput", "revision":film.revision(), "frame":0, "pointer":1,
        });
        request
            .as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        Ok(film.session.dispatch(serde_json::from_value(request)?)?)
    };
    let down = input(json!({"phase":"down", "point":from, "pixel":1, "time":0}))?;
    assert_eq!(down["state"]["transform"]["kind"], "rotate");
    let samples = [100., 200.].map(|angle| json!({"point":point(angle)}));
    let moved =
        input(json!({"phase":"move", "point":point(300.), "travel":210, "samples":samples}))?;
    assert_eq!(moved["state"]["transform"]["sequence"], 3);
    assert_eq!(moved["state"]["revision"], 0);
    assert_eq!(
        moved["state"]["transform"]["previewValues"][0]["values"]["rotation"],
        -60.
    );
    let done = input(json!({
        "phase":"up", "point":point(400.), "travel":210, "time":100,
    }))?;
    assert_eq!(done["change"]["fromRevision"], 0);
    assert_eq!(done["state"]["revision"], 1);
    assert_eq!(done["transformValues"][0]["values"]["rotation"], 40.);
    assert!(film.saved()?.contains(r#"rotation="40""#));
    Ok(())
}

#[test]
fn an_edit_in_the_picture_lands_on_the_matrix_asked_for_under_a_turned_scaled_group() -> Result<()>
{
    let mut film = film()?;
    let before = film.rows(&[1, 0])?;
    // A turn of 40 degrees about a point of the picture, then an uneven scale.
    let (sin, cos) = 40_f64.to_radians().sin_cos();
    let turn = [
        [cos, -sin, 220. - cos * 220. + sin * 60.],
        [sin, cos, 60. - sin * 220. - cos * 60.],
    ];
    let edit = after([[1.3, 0., -20.], [0., 0.8, 9.]], turn);
    film.session.dispatch(EditorCommand::TransformLayer {
        revision: film.revision(),
        frame: 0,
        layer: layer(&[1, 0]),
        matrix: edit,
    })?;
    let wanted = after(edit, before);
    let landed = film.rows(&[1, 0])?;
    for (got, want) in landed.iter().flatten().zip(wanted.iter().flatten()) {
        // What is written is rounded to a hundredth of a pixel and of a degree.
        assert!((got - want).abs() < 0.05, "{landed:?} != {wanted:?}");
    }
    // The group is scaled unevenly, so its turned child comes out skewed.
    let text = film.saved()?;
    let child = text.lines().find(|line| line.contains("Child")).unwrap();
    assert!(
        child.contains(" skew=\"") && child.contains(r#"pivot="10 5""#),
        "{child}"
    );
    // Every byte outside that one element is as it was written.
    let (head, tail) = CARD.split_once("    <rect name=\"Child\"").unwrap();
    let tail = tail.split_once('\n').unwrap().1;
    assert!(text.starts_with(head) && text.ends_with(tail));
    // One edit, one step back.
    film.session.dispatch(EditorCommand::Undo {
        revision: film.revision(),
    })?;
    assert_eq!(film.rows(&[1, 0])?, before);
    Ok(())
}

#[test]
fn a_child_drag_updates_its_groups_tentative_bounds() -> Result<()> {
    let mut film = film()?;
    let group = |film: &mut Film| {
        film.session.dispatch(EditorCommand::LayerGeometry {
            revision: film.revision(),
            frame: 0,
            layer: layer(&[1]),
        })
    };
    let accepted = group(&mut film)?;
    film.session.dispatch(EditorCommand::Select {
        revision: film.revision(),
        target: Some(Target::Layer {
            layer: layer(&[1, 0]),
        }),
        targets: None,
    })?;
    let rows = film.rows(&[1, 0])?;
    let [x, y] = rows.map(|[a, b, c]| a * 10. + b * 5. + c);
    let held = film.begin([x, y], Some(0.25))?;
    assert_eq!(held["transform"]["kind"], "move");
    film.update([x + 16., y + 7.], false)?;
    let preview = group(&mut film)?;
    assert_ne!(preview["localBounds"], accepted["localBounds"]);
    film.finish()?;
    assert_eq!(group(&mut film)?, preview);
    Ok(())
}

#[test]
fn an_autosaving_release_rebases_on_a_file_the_watcher_has_not_read() -> Result<()> {
    let mut film = film()?;
    film.begin([60., 50.], Some(1.))?;
    film.update([72., 61.], false)?;
    let outside = CARD.replace("#ffba64", "#975b48");
    fs::write(&film.card, &outside)?;

    let released = film.finish()?;
    assert!(released["state"]["transform"].is_null());
    assert_eq!(released["state"]["revision"], 1);
    assert_eq!(released["state"]["canUndo"], true);
    assert_eq!(film.saved()?, outside.replace("40 30", "52 41"));

    film.session.dispatch(EditorCommand::Undo {
        revision: film.revision(),
    })?;
    assert_eq!(film.saved()?, outside);
    assert!(!film.session.state().can_undo);
    Ok(())
}

#[test]
fn an_outside_change_to_the_artwork_under_an_unsaved_move_is_a_conflict() -> Result<()> {
    // A host that keeps a draft until Save. A session that writes as it goes
    // takes the change in instead.
    let mut film = film_saving(Saving::Manual)?;
    film.session.dispatch(EditorCommand::TransformLayer {
        revision: film.revision(),
        frame: 0,
        layer: layer(&[0]),
        matrix: [[1., 0., 5.], [0., 1., 0.]],
    })?;
    fs::write(&film.card, CARD.replace("#ffba64", "#00ff00"))?;
    let error = film
        .session
        .dispatch(EditorCommand::Save {
            revision: film.revision(),
        })
        .unwrap_err();
    assert_eq!(error.code, "diskConflict");
    assert!(Path::new(&film.card).exists());
    assert_eq!(
        fs::read_to_string(&film.card)?,
        CARD.replace("#ffba64", "#00ff00")
    );
    Ok(())
}
