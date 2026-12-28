//! Point queries on the exact integer grid of a sampled picture. Each
//! operation asks for its own taps. The caller memoizes them across the
//! graph and across the neighboring centers of a reconstructed color.
mod generated;
use super::{
    NOTHING, Shade,
    color::{light, stored},
};
use crate::{
    ColorSpace,
    filter::{Boundary, Composite, Input, Kernel, Operation as Op, Region, Step, Weights},
};

type Pixel = [i32; 2];
const RGBA: [usize; 4] = [0, 1, 2, 3];

fn straight(c: Shade) -> Shade {
    if c[3] <= 0. {
        return NOTHING;
    }
    // A negative bicubic lobe can carry a color above its alpha.
    let [r, g, b, a] = c;
    let [r, g, b] = [r, g, b].map(|v| (v / a).min(1.));
    [r, g, b, a]
}

fn premultiply(c: Shade) -> Shade {
    let [r, g, b, a] = c.map(|v| v.clamp(0., 1.));
    [r * a, g * a, b * a, a]
}

/// A missing tap queues work and the caller retries this step. Ask for
/// independent neighbors together. If one input decides which other
/// texels are needed, wait for that input before requesting any more.
pub(super) fn sample(
    step: &Step,
    p: Pixel,
    mut tap: impl FnMut(Input, Pixel) -> Option<Shade>,
) -> Shade {
    let mut read = |input, q| tap(input, q).unwrap_or(NOTHING);
    match &step.operation {
        Op::Flood(color) => color.map(f64::from),
        Op::Image(_) => unreachable!("nested grids use their own query"),
        Op::Alpha(src) => [0., 0., 0., read(*src, p)[3]],
        Op::Convert(src, space) => {
            let mut c = straight(read(*src, p));
            let convert = match space {
                ColorSpace::Linear => light,
                ColorSpace::Srgb => stored,
            };
            c[..3].iter_mut().for_each(|v| *v = convert(*v));
            premultiply(c)
        }
        Op::Matrix(src, m) => {
            let c = straight(read(*src, p));
            premultiply(RGBA.map(|i| {
                let row = &m[5 * i..][..5];
                c.iter()
                    .zip(row)
                    .fold(f64::from(row[4]), |sum, (v, k)| sum + v * f64::from(*k))
            }))
        }
        Op::Transfer(src, maps) => {
            let c = read(*src, p).map(|v| (v * 255.).round());
            premultiply(RGBA.map(|i| {
                let intervals = &maps[i];
                let a = if i == 3 { 255. } else { c[3].max(1.) };
                let t = c[i] * intervals.len() as f64 / a;
                let n = (t as usize).min(intervals.len() - 1);
                let [lo, hi] = intervals[n].map(f64::from);
                lo + (hi - lo) * (t - n as f64)
            }))
        }
        Op::Blend {
            source,
            backdrop,
            mode,
            composite,
        } => mode.combine(read(*source, p), read(*backdrop, p), true, *composite),
        Op::Composite {
            source,
            backdrop,
            operator,
        } => {
            let Some(top) = tap(*source, p) else {
                return NOTHING;
            };
            // An opaque source can hide an entire filtered shadow.
            let below = if *operator == Composite::Over && top[3] == 1. {
                NOTHING
            } else {
                tap(*backdrop, p).unwrap_or(NOTHING)
            };
            composite(*operator, top, below)
        }
        Op::Offset(src, delta) => read(*src, [0, 1].map(|i| p[i] - delta[i])),
        Op::Tile(src, cell) => {
            if cell.size().contains(&0) {
                return NOTHING;
            }
            read(
                *src,
                [0, 1]
                    .map(|i| cell.min[i] + (p[i] - cell.min[i]).rem_euclid(cell.size()[i] as i32)),
            )
        }
        Op::Displace {
            source,
            map,
            scale,
            channels,
        } => {
            let Some(color) = tap(*map, p) else {
                return NOTHING;
            };
            let c = straight(color);
            let pos = [0, 1].map(|i| {
                let delta = scale[i] * (c[channels[i]] as f32 - 0.5);
                p[i].saturating_add(delta.round() as i32)
            });
            tap(*source, pos).unwrap_or(NOTHING)
        }
        Op::Extrema {
            source,
            axis,
            distance,
            maximum,
        } => {
            let mut point = p;
            let [a, b, c] = [-distance, 0, *distance].map(|d| {
                point[*axis] = p[*axis] + d;
                read(*source, point)
            });
            let select = if *maximum { f64::max } else { f64::min };
            RGBA.map(|i| select(a[i], select(b[i], c[i])))
        }
        Op::Resample {
            source,
            axis,
            weights,
            ..
        } => {
            let mut total = NOTHING;
            let x = p[*axis];
            let mut tap = |coordinate, weight: f64| {
                let mut q = p;
                q[*axis] = coordinate;
                for (sum, value) in total.iter_mut().zip(read(*source, q)) {
                    *sum += value * weight;
                }
            };
            match weights {
                Weights::Halve => {
                    for (d, w) in (-1..=2).zip([1., 3., 3., 1.]) {
                        tap(2 * x + d, w / 8.);
                    }
                }
                Weights::Double => {
                    tap(x >> 1, 0.75);
                    tap((x >> 1) + if x & 1 == 0 { -1 } else { 1 }, 0.25);
                }
                Weights::Symmetric(w) => {
                    tap(x, f64::from(w[0]));
                    for (d, &k) in (1..).zip(&w[1..]) {
                        tap(x - d, f64::from(k));
                        tap(x + d, f64::from(k));
                    }
                }
            }
            total
        }
        Op::Convolve(src, kernel) => convolve(kernel, step.region, p, |q| read(*src, q)),
        Op::Lighting(src, lighting) => {
            generated::lighting(*lighting, step.region, p, |q| read(*src, q)[3])
        }
        Op::Noise(noise) => generated::noise(noise, p),
    }
}

fn composite(operator: Composite, s: Shade, d: Shade) -> Shade {
    let (a, b) = (s[3], d[3]);
    let [u, v] = match operator {
        Composite::Over => [1., 1. - a],
        Composite::In => [b, 0.],
        Composite::Out => [1. - b, 0.],
        Composite::Atop => [b, 1. - a],
        Composite::Xor => [1. - b, 1. - a],
        Composite::Lighter => [1., 1.],
        Composite::Arithmetic(weights) => {
            let [k, m, n, c] = weights.map(f64::from);
            let out = RGBA.map(|i| k * s[i] * d[i] + m * s[i] + n * d[i] + c);
            return out.map(|v| v.clamp(0., out[3].clamp(0., 1.)));
        }
    };
    RGBA.map(|i| (u * s[i] + v * d[i]).min(1.))
}

fn convolve(kernel: &Kernel, r: Region, p: Pixel, mut get: impl FnMut(Pixel) -> Shade) -> Shade {
    let mut sum = NOTHING;
    for (n, &w) in kernel.weights.iter().enumerate() {
        if w == 0. {
            continue;
        }
        let [n, width] = [n as i32, kernel.size[0] as i32];
        let mut q = [0, 1].map(|i| p[i] + [n % width, n / width][i] - kernel.target[i] as i32);
        if !r.contains(q) {
            if kernel.edge == Boundary::Transparent {
                continue;
            }
            for (i, x) in q.iter_mut().enumerate() {
                let length = r.size()[i] as i32;
                let t = *x - r.min[i];
                *x = r.min[i]
                    + match kernel.edge {
                        Boundary::Clamp => t.clamp(0, length - 1),
                        Boundary::Repeat => t.rem_euclid(length),
                        Boundary::Mirror => {
                            let at = t.rem_euclid(length * 2);
                            at.min(length * 2 - 1 - at)
                        }
                        Boundary::Transparent => unreachable!(),
                    };
            }
        }
        // Match the device's normalization and accumulation order. Even
        // a small difference can be amplified by the next negative weight.
        let bytes = get(q).map(|c| (c * 255.).round() as f32);
        let scale = if kernel.preserve_alpha {
            1. / bytes[3].max(1.)
        } else {
            1. / 255.
        };
        for (v, c) in sum.iter_mut().zip(bytes) {
            *v = f64::from((c * scale).mul_add(w, *v as f32));
        }
    }
    let bias = f64::from(kernel.bias);
    if kernel.preserve_alpha {
        let [r, g, b, _] = sum;
        premultiply([r + bias, g + bias, b + bias, get(p)[3]])
    } else {
        let a = (sum[3] + bias).clamp(0., 1.);
        let [r, g, b, _] = sum.map(|v| (v + bias * a).clamp(0., a));
        [r, g, b, a]
    }
}
