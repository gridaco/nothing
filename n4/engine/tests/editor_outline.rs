#![cfg(feature = "host-audio")]
//! What the editor draws for a layer, and how near a pointer has to come to pick one.

use anyhow::{Context, Result};
use n4_engine::editor::{EditorCommand, EditorSession, LayerRef, Target, hud::View};
use serde_json::{Value, json};
use std::path::Path;

const FRAME: u32 = 42;

fn session() -> Result<EditorSession> {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/signal-atlas");
    Ok(EditorSession::open(&example)?)
}

fn layer(layers: &[usize]) -> LayerRef {
    LayerRef {
        occurrence: "V1:survey@0".into(),
        layers: layers.to_vec(),
    }
}

fn outline(session: &mut EditorSession, layers: &[usize]) -> Result<Value> {
    let geometry = session.dispatch(EditorCommand::LayerGeometry {
        revision: 0,
        frame: FRAME,
        layer: layer(layers),
    })?;
    Ok(geometry["outline"].clone())
}

fn points(value: &Value) -> Vec<[f64; 2]> {
    serde_json::from_value(value.clone()).unwrap()
}

/// The first hit of a pick. `pixel` is given when the point comes from a pointer.
fn first(session: &mut EditorSession, point: [f64; 2], pixel: Option<f64>) -> Result<Value> {
    let hit = session.dispatch(EditorCommand::HitTest {
        revision: 0,
        frame: FRAME,
        point,
        pixel,
    })?;
    Ok(hit["hits"].get(0).cloned().unwrap_or(Value::Null))
}

#[test]
fn text_shows_its_baselines_and_a_path_its_contour_cut_to_what_shows() -> Result<()> {
    let mut session = session()?;
    // The film title is two lines of text.
    let title = outline(&mut session, &[2])?;
    let marks = title["marks"]
        .as_array()
        .context("the title has no marks")?;
    assert_eq!(marks.len(), 2);
    let showing = points(&title["showing"]);
    let (top, bottom) = (showing[0][1], showing[2][1]);
    let mut previous = top;
    for mark in marks {
        assert_eq!(mark["kind"], "baseline");
        let [from, to]: [[f64; 2]; 2] = [&mark["from"], &mark["to"]]
            .map(|point| serde_json::from_value(point.clone()).unwrap());
        // A baseline is level, runs left to right inside the box, and each lies under the last.
        assert_eq!(from[1], to[1]);
        assert!(from[0] < to[0] && from[0] >= showing[0][0] && to[0] <= showing[1][0]);
        assert!(
            from[1] > previous && from[1] <= bottom,
            "{from:?} in {top}..{bottom}"
        );
        previous = from[1];
    }

    // The transect is a curve inside a masked group. It starts left of the mask.
    let geometry = session.dispatch(EditorCommand::LayerGeometry {
        revision: 0,
        frame: FRAME,
        layer: layer(&[0, 1]),
    })?;
    let quad = points(&geometry["compositionQuad"]);
    let transect = &geometry["outline"];
    let showing = points(&transect["showing"]);
    let left = |corners: &[[f64; 2]]| corners.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
    assert!(
        left(&quad) < 354.,
        "the curve's own box reaches past the mask"
    );
    // The mask's bounds are those of its raster, a pixel wider than its shape.
    assert!(
        (353. ..=354.).contains(&left(&showing)),
        "what shows of it stops at the mask"
    );
    assert_eq!(transect["marks"].as_array().map(Vec::len), Some(1));
    assert_eq!(transect["marks"][0]["kind"], "contour");
    let d = transect["marks"][0]["d"].as_str().context("no path data")?;
    assert!(d.starts_with('M') && d.contains('C'), "{d}");

    // A plain rectangle and an image are their boxes: no marks.
    for plain in [&[3][..], &[0, 0]] {
        let outline = outline(&mut session, plain)?;
        assert_eq!(outline["showing"].as_array().map(Vec::len), Some(4));
        assert!(outline.get("marks").is_none(), "{outline}");
    }
    Ok(())
}

#[test]
fn a_pointer_picks_a_slender_layer_from_a_few_screen_pixels_away() -> Result<()> {
    let mut session = session()?;
    // The foot rule is a line one pixel thick at y 475, over the bare background.
    let rule = json!(layer(&[5]));
    assert_eq!(first(&mut session, [480.5, 475.2], None)?, rule);
    // A program's point is exact: three pixels below is a miss.
    assert_eq!(first(&mut session, [480.5, 478.5], None)?, Value::Null);
    // A pointer's point forgives three screen pixels, and no more.
    assert_eq!(first(&mut session, [480.5, 478.5], Some(1.))?, rule);
    assert_eq!(first(&mut session, [480.5, 482.5], Some(1.))?, Value::Null);
    // With the picture shown at half size, a screen pixel is two of the picture's.
    assert_eq!(first(&mut session, [480.5, 480.5], Some(2.))?, rule);

    // The index rule is five pixels tall, which is slender too.
    assert_eq!(first(&mut session, [70.5, 370.5], None)?, Value::Null);
    assert_eq!(
        first(&mut session, [70.5, 370.5], Some(1.))?,
        json!(layer(&[3]))
    );

    // The edge of a large shape stays exact. Two pixels left of the plate is a miss either way.
    assert_eq!(first(&mut session, [352.5, 270.5], None)?, Value::Null);
    assert_eq!(first(&mut session, [352.5, 270.5], Some(1.))?, Value::Null);
    // Inside the plate, the transect line in front is picked from beside it, over the image behind.
    let picture = session.render(0, FRAME)?;
    let orange = |y: u32| {
        let at = (4 * (y * picture.size[0] + 600)) as usize;
        let [r, g, b] = [picture.rgba[at], picture.rgba[at + 1], picture.rgba[at + 2]];
        r > 200 && g > 90 && g < 170 && b < 110
    };
    let top = (90..450)
        .find(|&y| orange(y))
        .context("no transect at x 600")?;
    let beside = [600.5, f64::from(top) - 2.5];
    assert_eq!(first(&mut session, beside, None)?, json!(layer(&[0, 0])));
    assert_eq!(
        first(&mut session, beside, Some(1.))?,
        json!(layer(&[0, 1]))
    );

    let refused = session
        .dispatch(EditorCommand::HitTest {
            revision: 0,
            frame: FRAME,
            point: [10., 10.],
            pixel: Some(0.),
        })
        .unwrap_err();
    assert_eq!(refused.code, "invalidRequest");
    Ok(())
}

#[test]
fn a_click_beside_the_picture_lets_go_of_the_selection() -> Result<()> {
    let mut session = session()?;
    session.dispatch(EditorCommand::SelectAt {
        revision: 0,
        frame: FRAME,
        point: [480.5, 200.5],
        pixel: Some(1.),
    })?;
    assert_eq!(session.state().selections.len(), 1);
    // The press and the release are both left of the picture, on a row with artwork at its edge.
    for point in [[-40., 200.], [-40., 200.]] {
        session.dispatch(EditorCommand::BeginMarquee {
            revision: 0,
            frame: FRAME,
            point,
            threshold: Some(4.),
            pixel: Some(1.),
        })?;
        session.dispatch(EditorCommand::FinishMarquee { revision: 0, point })?;
    }
    assert!(session.state().selections.is_empty());
    Ok(())
}

#[test]
fn the_outline_is_drawn_in_the_pixels_of_the_view_that_shows_it() -> Result<()> {
    let mut session = session()?;
    // The foot rule is a line along y 475. Its box runs from y 473 to y 477.
    session.dispatch(EditorCommand::Select {
        revision: 0,
        target: Some(Target::Layer { layer: layer(&[5]) }),
        targets: None,
    })?;
    let rows = |tile: &n4_engine::editor::hud::HudImage, x: u32, from: u32, to: u32| {
        (from..to)
            .filter_map(|y| {
                let at = 4 * ((y - tile.origin[1]) * tile.size[0] + x - tile.origin[0]) as usize;
                let color: [u8; 4] = tile.rgba[at..at + 4].try_into().unwrap();
                (color[3] > 0).then_some((y, color))
            })
            .collect::<Vec<_>>()
    };
    let outline = [37, 99, 235, 255];
    let detail = [96, 165, 250, 255];
    // Without a view the tile is in picture pixels. Only the box and detail
    // strokes occupy rows near the rule. The contour can cover partial pixels.
    let plain = session
        .render_hud(FRAME, None)?
        .context("the rule has no outline")?;
    let plain_rows = rows(&plain, 480, 470, 481);
    let opaque: Vec<_> = plain_rows
        .iter()
        .copied()
        .filter(|(_, color)| color[3] == 255)
        .collect();
    assert_eq!(opaque, [(473, outline), (477, outline)], "{plain_rows:?}");

    // A dense display shows the picture at four times its size, with the rule on row 200.
    let view = View {
        scale: 4.,
        origin: [-1600., -1700.],
        size: [800, 600],
        density: 2.,
    };
    let zoomed = session
        .render_hud(FRAME, Some(&view))?
        .context("the rule has no outline in the view")?;
    // At 2× density each line has exactly two rows, with transparent space
    // on either side instead of a second stroke.
    assert_eq!(
        rows(&zoomed, 400, 188, 213),
        [
            (191, outline),
            (192, outline),
            (199, detail),
            (200, detail),
            (207, outline),
            (208, outline),
        ]
    );
    // The rule runs past both sides of the surface, and the tile stops at its edges.
    assert_eq!((zoomed.origin[0], zoomed.size[0]), (0, 800));
    // The box is eight logical pixels high, so its perimeter handles are hidden.
    // The tile still reaches past the size meter below the bottom edge.
    assert_eq!(zoomed.origin[1], 184);
    assert_eq!(zoomed.origin[1] + zoomed.size[1], 264);

    // A view that shows another part of the picture has nothing to draw.
    let elsewhere = View {
        origin: [0., 0.],
        ..view
    };
    assert!(session.render_hud(FRAME, Some(&elsewhere))?.is_none());
    let refused = View { scale: -1., ..view };
    let error = session.render_hud(FRAME, Some(&refused)).err();
    assert_eq!(error.map(|error| error.code), Some("invalidRequest"));
    Ok(())
}
