//! Height-field lighting and seeded noise at one point of a filter.
use super::{Pixel, RGBA, Region, Shade, premultiply};
use crate::filter::{Light, Lighting, Noise, Reflection};

type Vector = [f64; 3];
fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn unit(v: Vector) -> Vector {
    let length = dot(v, v).sqrt().max(1e-20);
    v.map(|x| x / length)
}

pub(super) fn lighting(
    s: Lighting,
    region: Region,
    p: Pixel,
    mut alpha: impl FnMut(Pixel) -> f64,
) -> Shade {
    let scale = s.scale.map(f64::from);
    let height = f64::from(s.height);
    let z = alpha(p) * height;
    let [nx, ny] = [0, 1].map(|axis| {
        let lo = (p[axis] - 1).max(region.min[axis]);
        let hi = (p[axis] + 1).min(region.max[axis] - 1);
        if lo == hi {
            return 0.;
        }
        let (mut sum, mut weight) = (0., 0.);
        for d in -1..=1 {
            let mut q = p;
            q[1 - axis] += d;
            if region.contains(q) {
                let w = if d == 0 { 2. } else { 1. };
                q[axis] = hi;
                sum += w * alpha(q);
                q[axis] = lo;
                sum -= w * alpha(q);
                weight += w;
            }
        }
        -height * scale[axis] * 2. * sum / (weight * f64::from(hi - lo))
    });
    let normal = unit([nx, ny, 1.]);
    let mut intensity = 1.;
    let ray = match s.light {
        Light::Distant { direction } => direction.map(f64::from),
        Light::Point { position } | Light::Spot { position, .. } => {
            let [x, y] = [0, 1].map(|i| (f64::from(p[i]) - f64::from(s.origin[i])) / scale[i]);
            let delta = [0, 1, 2].map(|i| f64::from(position[i]) - [x, y, z][i]);
            let ray = unit(delta);
            if let Light::Spot {
                direction,
                exponent,
                cone_cosine,
                ..
            } = s.light
            {
                let axis = direction.map(f64::from);
                let c = -dot(axis, ray);
                intensity = if c > 0. {
                    c.powf(f64::from(exponent))
                } else {
                    0.
                };
                if let Some(cut) = cone_cosine {
                    let [dx, dy] = [0, 1].map(|i| (c * ray[i] + axis[i]) / scale[i]);
                    let rate = dx.hypot(dy) / dot(delta, delta).sqrt().max(1e-20);
                    intensity *= ((c - f64::from(cut)) / rate.max(1e-20) + 0.5).clamp(0., 1.);
                }
            }
            ray
        }
    };
    let amount = match s.reflection {
        Reflection::Diffuse { constant } => f64::from(constant) * dot(normal, ray),
        Reflection::Specular { constant, exponent } => {
            let halfway = unit([ray[0], ray[1], ray[2] + 1.]);
            f64::from(constant) * dot(normal, halfway).max(0.).powf(f64::from(exponent))
        }
    };
    let [r, g, b] = s
        .color
        .map(|v| (f64::from(v) * amount * intensity).clamp(0., 1.));
    let a = match s.reflection {
        Reflection::Diffuse { .. } => 1.,
        Reflection::Specular { .. } => r.max(g).max(b),
    };
    [r, g, b, a]
}

pub(super) fn noise(n: &Noise, p: Pixel) -> Shade {
    let mut sum = [0f32; 4];
    for octave in 0..n.octaves() {
        let [x, y] = [0, 1].map(|i| n.cell(i, p[i], octave));
        let [u, v] = [x[2], y[2]].map(|t| t * t * (3. - 2. * t));
        let mix = |a, b, t| a + (b - a) * t;
        for channel in RGBA {
            let corner = |i: usize, j: usize| {
                let col = n.lattice.order[x[i] as usize];
                let index = n.lattice.order[col.wrapping_add(y[j] as u8) as usize];
                let [dx, dy] = n.lattice.gradients[index as usize];
                dx[channel] * (x[2] - i as f32) + dy[channel] * (y[2] - j as f32)
            };
            let a = mix(corner(0, 0), corner(1, 0), u);
            let b = mix(corner(0, 1), corner(1, 1), u);
            let sample: f32 = mix(a, b, v);
            let value = if n.fractal { sample } else { sample.abs() };
            sum[channel] += value / (1u32 << octave) as f32;
        }
    }
    premultiply(sum.map(|v| f64::from(if n.fractal { (1. + v) * 0.5 } else { v })))
}
