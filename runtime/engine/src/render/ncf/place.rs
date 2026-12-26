//! Where a drawable stands in what holds it.
use super::{Element, attach, finite_scalar, moment::Moment, place_fits};
use anyhow::{Context, Result, ensure};
use nothing_format::ncf;
use nothing_picture::Place;

pub(crate) const POSE_ATTRIBUTES: [(&str, f64); 8] = [
    ("translate-x", 0.),
    ("translate-y", 0.),
    ("pivot-x", 0.),
    ("pivot-y", 0.),
    ("rotate", 0.),
    ("skew-x", 0.),
    ("scale-x", 1.),
    ("scale-y", 1.),
];

pub(super) fn pose_values(ctx: &Moment<'_>, node: Element<'_, '_>) -> Result<[f64; 8]> {
    let mut values = [0.; 8];
    let fields = ctx
        .pose
        .and_then(|pose| pose.fields(ctx.file.doc.path(), node.range().start, ctx.sample.time));
    for (index, (value, (name, default))) in values.iter_mut().zip(POSE_ATTRIBUTES).enumerate() {
        *value = if let Some(held) = fields.and_then(|fields| fields[index]) {
            held
        } else {
            ctx.number(node, name, Some(default))?
        };
        finite_scalar(*value)
            .with_context(|| ctx.error(node, format!("{name} exceeds native coordinates")))?;
    }
    Ok(values)
}

pub(super) fn transform(ctx: &Moment<'_>, node: Element<'_, '_>) -> Result<Option<Place>> {
    if ctx.rig.is_some() && ncf::motion::painted::in_warp(node) {
        // Groups below a warp are baked into the mesh before the lattice bends it.
        return Ok(Some(Place::HERE));
    }
    let [tx, ty, px, py, rotate, skew, sx, sy] = pose_values(ctx, node)?;
    // Collapsed rig groups can contain a chain that refuses this sample.
    // Give them their singular place, so that those descendants are still evaluated.
    let is_flat = [sx, sy].iter().any(|&scale| scale as f32 == 0.);
    if is_flat && ctx.rig.is_none() {
        return Ok(None);
    }
    ensure!(
        skew.abs() < 90.,
        "{}",
        ctx.error(node, "skew-x must be between -90 and 90 degrees")
    );
    let slanted = Place {
        across: [1., skew.to_radians().tan(), 0.],
        ..Place::HERE
    };
    let turned = Place::turned(rotate).after(&slanted);
    let place = turned.after(&Place::scaled([sx, sy]));
    // The pivot stays where it is.
    let [x, y] = place.at([px, py]);
    let place = place.moved([tx + px - x, ty + py - y]);
    ensure!(
        place_fits(&place),
        "{}",
        ctx.error(node, "transform exceeds native coordinates")
    );
    attach::transform(ctx, node, place).map(Some)
}

#[cfg(feature = "host-audio")]
pub(super) fn output_scale(
    output: [u32; 2],
    viewport: [f64; 2],
    standalone: bool,
) -> Result<Place> {
    if standalone && output != viewport.map(|n| n.ceil() as u32) {
        let place = Place::scaled([0, 1].map(|axis| f64::from(output[axis]) / viewport[axis]));
        ensure!(place_fits(&place), "nonfinite computed coordinate");
        Ok(place)
    } else {
        Ok(Place::HERE)
    }
}
