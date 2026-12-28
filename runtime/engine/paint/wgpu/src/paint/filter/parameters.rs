//! Each entry point reads its own slice of the numbers buffer. All indices,
//! offsets and small enumerations here fit exactly in a float.
use nothing_picture::{
    ColorSpace,
    filter::{Boundary, Composite, Light, Operation as Op, Reflection, Step, Weights},
};

/// Shader name and an upper estimate of the number of taps per pixel.
pub(super) fn write(step: &Step, data: &mut Vec<f32>) -> (&'static str, u32) {
    let flag = |on: bool| if on { 1. } else { 0. };
    let name = match &step.operation {
        Op::Flood(color) => {
            data.extend(color);
            "flood"
        }
        Op::Image(_) => "copy_grid",
        Op::Alpha(_) => "alpha_only",
        Op::Convert(_, space) => {
            if *space == ColorSpace::Linear {
                "linearize"
            } else {
                "encode"
            }
        }
        Op::Matrix(_, m) => {
            data.extend(m);
            "color_matrix"
        }
        Op::Transfer(_, functions) => {
            data.extend(functions.iter().map(|f| f.len() as f32));
            for intervals in functions.iter() {
                for pair in intervals {
                    data.extend(pair);
                }
            }
            "transfer"
        }
        Op::Blend {
            mode, composite, ..
        } => {
            data.extend([*mode as u32 as f32, flag(*composite)]);
            "mix_images"
        }
        Op::Composite { operator, .. } => {
            match *operator {
                Composite::Over => data.push(0.),
                Composite::In => data.push(1.),
                Composite::Out => data.push(2.),
                Composite::Atop => data.push(3.),
                Composite::Xor => data.push(4.),
                Composite::Lighter => data.push(5.),
                Composite::Arithmetic(k) => {
                    data.push(6.);
                    data.extend(k);
                }
            }
            "composite"
        }
        Op::Offset(_, delta) => {
            data.extend(delta.map(|x| x as f32));
            "shift"
        }
        Op::Tile(_, cell) => {
            data.extend(super::rect(*cell).map(|x| x as f32));
            "tile"
        }
        Op::Displace {
            scale, channels, ..
        } => {
            data.extend(scale);
            data.extend(channels.map(|v| v as f32));
            "displace"
        }
        Op::Extrema {
            axis,
            distance,
            maximum,
            ..
        } => {
            data.extend([*axis as f32, *distance as f32, flag(*maximum)]);
            return ("extrema", 3);
        }
        Op::Resample { axis, weights, .. } => {
            data.push(*axis as f32);
            return match weights {
                Weights::Halve => ("downsample", 4),
                Weights::Double => ("upsample", 2),
                Weights::Symmetric(w) => {
                    data.push(w.len() as f32);
                    data.extend(w);
                    ("weighted_sum", 2 * w.len() as u32 - 1)
                }
            };
        }
        Op::Convolve(_, kernel) => {
            data.extend(kernel.size.map(|u| u as f32));
            data.extend(kernel.target.map(|u| u as f32));
            let edge = match kernel.edge {
                Boundary::Transparent => 0.,
                Boundary::Clamp => 1.,
                Boundary::Repeat => 2.,
                Boundary::Mirror => 3.,
            };
            data.extend([edge, kernel.bias, flag(kernel.preserve_alpha)]);
            data.extend(&kernel.weights);
            return ("convolve", kernel.weights.len() as u32 + 1);
        }
        Op::Lighting(_, s) => {
            data.extend(s.scale);
            data.extend(s.origin);
            data.extend(s.color);
            data.push(s.height);
            match s.reflection {
                Reflection::Diffuse { constant } => data.extend([constant, 0., 0.]),
                Reflection::Specular { constant, exponent } => {
                    data.extend([constant, exponent, 1.])
                }
            }
            match s.light {
                Light::Distant { direction } => {
                    data.push(0.);
                    data.extend(direction);
                }
                Light::Point { position } => {
                    data.push(1.);
                    data.extend(position);
                }
                Light::Spot {
                    position,
                    direction,
                    exponent,
                    cone_cosine,
                } => {
                    data.push(2.);
                    data.extend(position);
                    data.extend(direction);
                    data.extend([exponent, cone_cosine.unwrap_or(-1.)]);
                }
            }
            return ("lighting", 9);
        }
        Op::Noise(noise) => {
            data.extend([noise.octaves() as f32, flag(noise.fractal)]);
            data.extend(noise.lattice.order.map(f32::from));
            for [x, y] in &noise.lattice.gradients {
                data.extend(x);
                data.extend(y);
            }
            for octave in 0..noise.octaves() {
                for axis in 0..2 {
                    for v in step.region.min[axis]..step.region.max[axis] {
                        data.extend(noise.cell(axis, v, octave));
                    }
                }
            }
            return ("noise", 12 * noise.octaves().max(1));
        }
    };
    (name, 2)
}
