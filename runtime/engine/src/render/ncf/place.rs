//! Where a drawable stands in what holds it.
use super::{Element, attach, finite_scalar, moment::Moment};
use anyhow::{Context, Result, ensure};
use nothing_format::ncf;
use nothing_picture::Place;
use skia_safe::Matrix;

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

/// An affine matrix as a picture holds it.
pub(super) fn as_data(matrix: &Matrix) -> Place {
    Place {
        across: [matrix[0], matrix[1], matrix[2]].map(f64::from),
        down: [matrix[3], matrix[4], matrix[5]].map(f64::from),
    }
}

pub(super) fn as_matrix(place: &Place) -> Matrix {
    let [[a, b, c], [d, e, f]] = [place.across, place.down].map(|row| row.map(|n| n as f32));
    Matrix::new_all(a, b, c, d, e, f, 0., 0., 1.)
}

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

pub(super) fn transform(ctx: &Moment<'_>, node: Element<'_, '_>) -> Result<Option<Matrix>> {
    if ctx.rig.is_some() && ncf::motion::painted::in_warp(node) {
        // Groups below a warp are baked into the mesh before the lattice bends it.
        return Ok(Some(Matrix::new_identity()));
    }
    let [tx, ty, px, py, rotate, skew, sx, sy] = pose_values(ctx, node)?.map(|v| v as f32);
    // Collapsed rig groups can contain a chain that refuses this sample.
    // Give them their singular matrix, so that those descendants are still evaluated.
    if (sx == 0. || sy == 0.) && ctx.rig.is_none() {
        return Ok(None);
    }
    ensure!(
        (-90. ..90.).contains(&skew) && skew != -90.,
        "{}",
        ctx.error(node, "skew-x must be between -90 and 90 degrees")
    );
    let k = skew.to_radians().tan();
    let (s, c) = rotate.to_radians().sin_cos();
    let (a, b, d, e) = (c * sx, (c * k - s) * sy, s * sx, (s * k + c) * sy);
    let matrix = Matrix::new_all(
        a,
        b,
        tx + px - a * px - b * py,
        d,
        e,
        ty + py - d * px - e * py,
        0.,
        0.,
        1.,
    );
    ensure!(
        matrix.is_finite(),
        "{}",
        ctx.error(node, "transform exceeds native coordinates")
    );
    attach::transform(ctx, node, matrix).map(Some)
}

#[cfg(feature = "host-audio")]
pub(super) fn output_scale(
    output: [u32; 2],
    viewport: [f64; 2],
    standalone: bool,
) -> Result<Matrix> {
    if standalone && output != viewport.map(|n| n.ceil() as u32) {
        Ok(Matrix::scale((
            finite_scalar(f64::from(output[0]) / viewport[0])?,
            finite_scalar(f64::from(output[1]) / viewport[1])?,
        )))
    } else {
        Ok(Matrix::new_identity())
    }
}
