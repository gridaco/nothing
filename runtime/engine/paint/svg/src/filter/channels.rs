use nothing_picture::{Blend, ColorSpace, filter::Composite};
use usvg::filtra_types as ft;

pub(super) fn blend(mode: ft::BlendMode) -> Blend {
    match mode {
        ft::BlendMode::Normal => Blend::Normal,
        ft::BlendMode::Multiply => Blend::Multiply,
        ft::BlendMode::Screen => Blend::Screen,
        ft::BlendMode::Overlay => Blend::Overlay,
        ft::BlendMode::Darken => Blend::Darken,
        ft::BlendMode::Lighten => Blend::Lighten,
        ft::BlendMode::ColorDodge => Blend::ColorDodge,
        ft::BlendMode::ColorBurn => Blend::ColorBurn,
        ft::BlendMode::HardLight => Blend::HardLight,
        ft::BlendMode::SoftLight => Blend::SoftLight,
        ft::BlendMode::Difference => Blend::Difference,
        ft::BlendMode::Exclusion => Blend::Exclusion,
        ft::BlendMode::Hue => Blend::Hue,
        ft::BlendMode::Saturation => Blend::Saturation,
        ft::BlendMode::Color => Blend::Color,
        ft::BlendMode::Luminosity => Blend::Luminosity,
    }
}

pub(super) fn operator(op: ft::CompositeOperator) -> Composite {
    use ft::CompositeOperator as O;
    match op {
        O::Over => Composite::Over,
        O::In => Composite::In,
        O::Out => Composite::Out,
        O::Atop => Composite::Atop,
        O::Xor => Composite::Xor,
        O::Lighter => Composite::Lighter,
        O::Arithmetic { k1, k2, k3, k4 } => Composite::Arithmetic([k1, k2, k3, k4]),
    }
}

pub(super) fn rgb(c: ft::Color, space: ColorSpace) -> [f32; 3] {
    [c.r, c.g, c.b].map(|v| match space {
        ColorSpace::Srgb => v,
        ColorSpace::Linear if v <= 0.04045 => v / 12.92,
        ColorSpace::Linear => ((v + 0.055) / 1.055).powf(2.4),
    })
}

pub(super) fn matrix(m: &ft::ColorMatrix) -> [f32; 20] {
    use ft::ColorMatrix as M;
    let (cos, sin) = match *m {
        M::Matrix(values) => return values,
        M::LuminanceToAlpha => {
            let mut values = [0.; 20];
            values[15..18].copy_from_slice(&[0.2126, 0.7152, 0.0722]);
            return values;
        }
        M::Saturate(amount) => (amount, 0.),
        M::HueRotate(degrees) => {
            let (sin, cos) = degrees.to_radians().sin_cos();
            (cos, sin)
        }
    };
    // Both forms interpolate from the same gray matrix to identity.
    // Hue rotation adds the perpendicular component.
    let gray = [0.213, 0.715, 0.072];
    let perpendicular = [
        [-0.213, -0.715, 0.928],
        [0.143, 0.14, -0.283],
        [-0.787, 0.715, 0.072],
    ];
    let mut values = [0.; 20];
    for row in 0..3 {
        for col in 0..3 {
            let id = if row == col { 1. } else { 0. };
            values[5 * row + col] =
                gray[col] + cos * (id - gray[col]) + sin * perpendicular[row][col];
        }
    }
    values[18] = 1.;
    values
}

pub(super) fn intervals(function: &ft::TransferFunction) -> Vec<[f32; 2]> {
    use ft::TransferFunction as F;
    match function {
        F::Table(t) if t.len() > 1 => t.windows(2).map(|p| [p[0], p[1]]).collect(),
        F::Discrete(t) | F::Table(t) if !t.is_empty() => t.iter().map(|&v| [v, v]).collect(),
        F::Identity | F::Discrete(_) | F::Table(_) => vec![[0., 1.]],
        F::Linear { slope, intercept } => vec![[*intercept, intercept + slope]],
        F::Gamma {
            amplitude,
            exponent,
            offset,
        } => {
            // One interval per byte, still interpolating fractional
            // straight components of partially transparent colors.
            let value = |i| amplitude * (i as f32 / 255.).powf(*exponent) + offset;
            (0..255).map(|i| [value(i), value(i + 1)]).collect()
        }
    }
}
