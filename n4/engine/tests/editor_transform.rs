#![cfg(feature = "host-audio")]
//! Moving, turning and scaling a layer by its handles, and what that writes.

use anyhow::Result;
use n4_engine::editor::{EditorCommand, EditorSession, HandleKind, LayerRef, Saving, hud::View};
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
    _folder: tempfile::TempDir,
    card: std::path::PathBuf,
    session: EditorSession,
}

fn film() -> Result<Film> {
    film_saving(Saving::Auto)
}

fn film_saving(saving: Saving) -> Result<Film> {
    let folder = tempfile::tempdir()?;
    fs::write(folder.path().join("composition.n4"), INDEX)?;
    let card = folder.path().join("card.xml");
    fs::write(&card, CARD)?;
    let session = EditorSession::open_saving(folder.path(), saving)?;
    Ok(Film {
        _folder: folder,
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
        let at = (y * 320 + x) * 4;
        Ok([frame.rgba[at], frame.rgba[at + 1], frame.rgba[at + 2]])
    }

    /// The text the working edit holds for the card, by saving it.
    fn saved(&mut self) -> Result<String> {
        self.session.dispatch(EditorCommand::Save {
            revision: self.revision(),
        })?;
        Ok(fs::read_to_string(&self.card)?)
    }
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
    near(film.rows(&[0])?, [[1., 0., 52.4], [0., 1., 41.]]);
    assert_eq!(film.colour(45, 35)?, GROUND);
    assert_eq!(film.colour(125, 75)?, PLATE);
    // With the constraint the move keeps to its longer axis.
    film.update([72.4, 61.], true)?;
    near(film.rows(&[0])?, [[1., 0., 52.4], [0., 1., 30.]]);
    film.update([72.4, 61.], false)?;
    let done = film.finish()?;
    assert_eq!(done["transform"], Value::Null);
    assert_eq!(done["canUndo"], true);
    assert_eq!(done["dirty"], false);
    // The pointer is still over the layer it let go of, where a press would move it again.
    assert_eq!(done["handle"]["kind"], "move");
    // The gesture is written when it is let go, and the file differs by that one value.
    assert_eq!(
        fs::read_to_string(&film.card)?,
        CARD.replace(r#"position="40 30""#, r#"position="52.4 41""#)
    );
    assert_eq!(
        film.saved()?,
        CARD.replace(r#"position="40 30""#, r#"position="52.4 41""#)
    );

    // One gesture is one step of history.
    film.session.dispatch(EditorCommand::Undo {
        revision: film.revision(),
    })?;
    assert_eq!(film.colour(60, 50)?, PLATE);
    assert_eq!(film.session.state().can_undo, false);
    assert_eq!(film.saved()?, CARD);

    // A drag that returns to where it began changes nothing and leaves no history.
    film.begin([60., 50.], Some(1.))?;
    film.update([90., 90.], false)?;
    film.update([60., 50.], false)?;
    let done = film.finish()?;
    assert_eq!(done["canUndo"], false);
    assert_eq!(done["dirty"], false);

    // A cancelled drag puts the layer back.
    film.begin([60., 50.], Some(1.))?;
    film.update([10., 10.], false)?;
    assert_eq!(film.colour(60, 50)?, GROUND);
    film.session.dispatch(EditorCommand::CancelTransform {
        revision: film.revision(),
    })?;
    assert_eq!(film.colour(60, 50)?, PLATE);
    assert_eq!(film.session.state().dirty, false);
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
    film.finish()?;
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
    assert_eq!(film.colour(30, 50)?, PLATE);
    assert_eq!(film.colour(50, 50)?, GROUND);
    film.finish()?;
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
