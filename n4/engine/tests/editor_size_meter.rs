#![cfg(feature = "host-audio")]
//! Picture-pixel size feedback through the editor session and the raster HUD.

use anyhow::{Context, Result, ensure};
use n4_engine::editor::{
    EditorCommand, EditorSession, LayerRef, Target,
    hud::{HudImage, View},
};
use std::fs;

const FILL: [u8; 4] = [37, 99, 235, 255];

fn layer(index: usize) -> LayerRef {
    LayerRef {
        occurrence: "V1:card@0".into(),
        layers: vec![index],
    }
}

fn quad(session: &mut EditorSession, index: usize) -> Result<[[f64; 2]; 4]> {
    let geometry = session.dispatch(EditorCommand::LayerGeometry {
        revision: 0,
        frame: 0,
        layer: layer(index),
    })?;
    Ok(serde_json::from_value(geometry["compositionQuad"].clone())?)
}

fn select(session: &mut EditorSession, indices: &[usize]) -> Result<()> {
    session.dispatch(EditorCommand::Select {
        revision: 0,
        target: None,
        targets: Some(
            indices
                .iter()
                .map(|&index| Target::Layer {
                    layer: layer(index),
                })
                .collect(),
        ),
    })?;
    Ok(())
}

fn dot([x, y]: [f64; 2], [u, v]: [f64; 2]) -> f64 {
    x * u + y * v
}

fn pill_extent(
    tile: &HudImage,
    view: &View,
    anchor: [f64; 2],
    tangent: [f64; 2],
    outward: [f64; 2],
) -> Result<[f64; 2]> {
    let anchor: [f64; 2] =
        std::array::from_fn(|axis| anchor[axis] * view.scale + view.origin[axis]);
    let width = tile.size[0] as usize;
    let mut low = [f64::INFINITY; 2];
    let mut high = [f64::NEG_INFINITY; 2];
    for (i, rgba) in tile.rgba.chunks_exact(4).enumerate() {
        if rgba != FILL {
            continue;
        }
        let position = [
            ((i % width) as f64 + f64::from(tile.origin[0]) + 0.5 - anchor[0]) / view.density,
            ((i / width) as f64 + f64::from(tile.origin[1]) + 0.5 - anchor[1]) / view.density,
        ];
        let away = dot(outward, position);
        // The outline and handles share the pill's blue. Sample past the
        // half-width of a corner handle, in the outward direction.
        if away <= 5. {
            continue;
        }
        for (axis, coordinate) in [dot(tangent, position), away].into_iter().enumerate() {
            low[axis] = low[axis].min(coordinate);
            high[axis] = high[axis].max(coordinate);
        }
    }
    ensure!(low[0].is_finite(), "the HUD has no meter fill");
    // The pill projects to eighteen logical pixels across the side, six
    // logical pixels away from it. Fully opaque pixels miss the antialiasing.
    assert!((low[1] - 6.).abs() < 2., "near edge: {low:?}");
    assert!((high[1] - 24.).abs() < 2., "far edge: {high:?}");
    assert!(
        (low[0] + high[0]).abs() < 2.,
        "not centered: {low:?}, {high:?}"
    );
    let size = std::array::from_fn(|axis| high[axis] - low[axis]);
    assert!(size[0] > 30., "pill too narrow: {size:?}");
    Ok(size)
}

#[test]
fn a_size_meter_follows_the_bottom_facing_side_and_keeps_its_screen_size() -> Result<()> {
    let project = tempfile::tempdir()?;
    fs::write(
        project.path().join("composition.timeline"),
        "composition fps 24/1 size 500x350\n[0,24) V1 card\n",
    )?;
    fs::write(
        project.path().join("card.xml"),
        r##"<sequence background="#102030">
  <rect position="230 58" width="72" height="58" rotation="60" scale="1.25 1" fill="#ffba64"/>
  <rect position="320 140" width="45" height="50" fill="#ffba64"/>
</sequence>
"##,
    )?;
    let mut session = EditorSession::open(project.path())?;
    let rotated = quad(&mut session, 0)?;
    let other = quad(&mut session, 1)?;
    select(&mut session, &[0])?;

    // The local right side, from top-right to bottom-right, faces down most
    // strongly at this pose. The meter is parallel to and centered on it.
    let [a, b] = [rotated[1], rotated[2]];
    let [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    let length = dx.hypot(dy);
    let tangent = [dx / length, dy / length];
    let outward = [dy / length, -dx / length];
    let anchor = [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.];
    let view = View {
        scale: 1.,
        origin: [12., 25.],
        size: [1000, 800],
        density: 1.,
    };
    let measure = |view: &View| -> Result<_> {
        let tile = session
            .render_hud(0, Some(view))?
            .context("no selection HUD")?;
        pill_extent(&tile, view, anchor, tangent, outward)
    };
    let plain = measure(&view)?;
    for changed in [
        View { scale: 1.6, ..view },
        View {
            scale: 1.6,
            density: 2.,
            ..view
        },
    ] {
        let resized = measure(&changed)?;
        for (a, b) in plain.into_iter().zip(resized) {
            assert!(
                (a - b).abs() < 2.,
                "pill changes with the view: {plain:?}, {resized:?}"
            );
        }
    }

    let center = [
        rotated[0][0].midpoint(rotated[2][0]),
        rotated[0][1].midpoint(rotated[2][1]),
    ];
    session.dispatch(EditorCommand::BeginTransform {
        revision: 0,
        frame: 0,
        point: center,
        pixel: None,
    })?;
    session.dispatch(EditorCommand::UpdateTransform {
        revision: 0,
        point: [center[0] + 24., center[1]],
        constrain: false,
    })?;
    let moved = session
        .render_hud(0, Some(&view))?
        .context("no tentative selection HUD")?;
    pill_extent(
        &moved,
        &view,
        [anchor[0] + 24., anchor[1]],
        tangent,
        outward,
    )?;
    session.dispatch(EditorCommand::CancelTransform { revision: 0 })?;
    assert_eq!(session.state().revision, 0);

    // Multiple selections have one horizontal pill on the union's bottom.
    select(&mut session, &[0, 1])?;
    let vertices = rotated.into_iter().chain(other);
    let left = vertices.clone().map(|p| p[0]).fold(f64::INFINITY, f64::min);
    let right = vertices
        .clone()
        .map(|p| p[0])
        .fold(f64::NEG_INFINITY, f64::max);
    let bottom = vertices.map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);
    let tile = session
        .render_hud(0, Some(&view))?
        .context("no multi-selection HUD")?;
    pill_extent(
        &tile,
        &view,
        [(left + right) / 2., bottom],
        [1., 0.],
        [0., 1.],
    )?;
    Ok(())
}
