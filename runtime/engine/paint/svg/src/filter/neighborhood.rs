use super::{Input, Op, Plan, Region, Target, channels, ft};
use anyhow::Result;
use filtra_core::{
    IntRect,
    blur::{Blur, Op as Pass},
};
use nothing_picture::filter::{Boundary, Composite, Kernel, Light, Weights};

fn rect(r: Region) -> IntRect {
    IntRect::new(r.min[0], r.min[1], r.max[0], r.max[1])
}

impl Plan {
    pub(super) fn blur(
        &mut self,
        mut source: Input,
        target: Region,
        sigma: [f32; 2],
    ) -> Result<Input> {
        let sigma = [0, 1].map(|i| sigma[i].max(0.) * self.scale[i]);
        let mut region = self.region(source);
        // Use the same discrete weights and finite support for picking and
        // painting. Even a huge radius only needs short separable sums.
        match Blur::new(sigma, rect(region), rect(target)) {
            Blur::Unchanged => {}
            Blur::Transparent => return self.add(target, Op::Flood([0.; 4])),
            Blur::Decimated { passes, weights } => {
                for pass in passes {
                    for (axis, op) in pass.ops.into_iter().enumerate() {
                        let weights = match op {
                            Pass::Copy => continue,
                            Pass::Halve => Weights::Halve,
                            Pass::Double => Weights::Double,
                            Pass::Gauss => Weights::Symmetric(
                                weights[axis]
                                    .iter()
                                    .map(|&v| f32::from(v) / 32768.)
                                    .collect(),
                            ),
                        };
                        region.min[axis] = pass.spans[axis].0 as i32;
                        region.max[axis] = pass.spans[axis].1 as i32;
                        source = self.add(
                            region,
                            Op::Resample {
                                source,
                                axis,
                                weights,
                                keep_fraction: axis == 0 && pass.ops[1] != Pass::Copy,
                            },
                        )?;
                    }
                }
            }
        }
        // Each complete two-axis sum returns to bytes. A change of
        // support still needs a transparent margin or crop.
        if region == target {
            Ok(source)
        } else {
            self.add(target, Op::Offset(source, [0; 2]))
        }
    }

    pub(super) fn shadow(
        &mut self,
        source: Input,
        dst: Target,
        shadow: &ft::DropShadow,
    ) -> Result<Input> {
        let delta = self.offset(shadow.dx, shadow.dy);
        let before = Region {
            min: [0, 1].map(|i| dst.region.min[i] - delta[i]),
            max: [0, 1].map(|i| dst.region.max[i] - delta[i]),
        }
        .intersect(dst.bounds);
        let blurred = self.blur(source, before, [shadow.std_dev_x, shadow.std_dev_y])?;
        let c = shadow.color.with_opacity(shadow.opacity);
        let mut matrix = [0.; 20];
        [matrix[4], matrix[9], matrix[14]] = channels::rgb(c, dst.space);
        matrix[18] = c.a;
        let tint = self.add(before, Op::Matrix(blurred, matrix))?;
        let backdrop = self.add(dst.region, Op::Offset(tint, delta))?;
        self.add(
            dst.region,
            Op::Composite {
                source,
                backdrop,
                operator: Composite::Over,
            },
        )
    }

    pub(super) fn morphology(
        &mut self,
        mut source: Input,
        dst: Target,
        m: &ft::Morphology,
    ) -> Result<Input> {
        let maximum = m.operator == ft::MorphologyOperator::Dilate;
        let mut region = self.region(source);
        if m.radius_x > 0. && m.radius_y > 0. {
            let radii = [0, 1].map(|axis| {
                let length = [m.radius_x, m.radius_y][axis];
                ((length * self.scale[axis]).round() as i32).min(dst.bounds.size()[axis] as i32)
            });
            // Outside the input every channel is zero. If the kernel
            // cannot fit, every minimum includes a transparent tap.
            if !maximum && (0..2).any(|i| 2 * radii[i] + 1 > region.size()[i] as i32) {
                return self.add(dst.region, Op::Flood([0.; 4]));
            }
            for (axis, radius) in radii.into_iter().enumerate() {
                let mut reach = 0;
                while reach < radius {
                    // Each prior result covers 2*reach+1 neighbors.
                    // Three adjacent copies can triple that width.
                    let distance = (radius - reach).min(2 * reach + 1);
                    reach += distance;
                    let extent = if reach == radius {
                        dst.region
                    } else {
                        dst.bounds
                    };
                    region.min[axis] = extent.min[axis];
                    region.max[axis] = extent.max[axis];
                    source = self.add(
                        region,
                        Op::Extrema {
                            source,
                            axis,
                            distance,
                            maximum,
                        },
                    )?;
                }
            }
        }
        if region == dst.region {
            Ok(source)
        } else {
            self.add(dst.region, Op::Offset(source, [0; 2]))
        }
    }
}

pub(super) fn kernel(c: &ft::ConvolveMatrix) -> Option<Kernel> {
    let mut size = [c.order_x, c.order_y];
    if size.contains(&0) {
        size = [3, 3];
    }
    if u64::from(size[0]) * u64::from(size[1]) != c.kernel.len() as u64 {
        return None;
    }
    let target = [0, 1].map(|i| {
        [c.target_x, c.target_y][i]
            .and_then(|v| u32::try_from(v).ok())
            .filter(|&v| v < size[i])
            .unwrap_or(size[i] / 2)
    });
    let sum = c.kernel.iter().copied().map(f64::from).sum::<f64>();
    let divisor = c
        .divisor
        .filter(|&v| v != 0. && v.is_finite())
        .map(f64::from)
        .unwrap_or(if sum == 0. { 1. } else { sum });
    let edge = match c.edge_mode {
        ft::EdgeMode::None => Boundary::Transparent,
        ft::EdgeMode::Duplicate => Boundary::Clamp,
        ft::EdgeMode::Wrap => Boundary::Repeat,
        ft::EdgeMode::Mirror => Boundary::Mirror,
    };
    // Convolution rotates the matrix through half a turn.
    let weights = c
        .kernel
        .iter()
        .rev()
        .map(|&v| (f64::from(v) / divisor) as f32)
        .collect();
    Some(Kernel {
        size,
        target,
        edge,
        weights,
        bias: c.bias,
        preserve_alpha: c.preserve_alpha,
    })
}

pub(super) fn light(source: ft::LightSource) -> Light {
    match source {
        ft::LightSource::Distant(s) => {
            let (y, x) = s.azimuth.to_radians().sin_cos();
            let (z, r) = s.elevation.to_radians().sin_cos();
            Light::Distant {
                direction: [x * r, y * r, z],
            }
        }
        ft::LightSource::Point(p) => Light::Point {
            position: [p.x, p.y, p.z],
        },
        ft::LightSource::Spot(s) => {
            let d = [
                s.points_at_x - s.x,
                s.points_at_y - s.y,
                s.points_at_z - s.z,
            ];
            let len = d.iter().map(|x| x * x).sum::<f32>().sqrt();
            Light::Spot {
                position: [s.x, s.y, s.z],
                direction: if len > 0. {
                    d.map(|x| x / len)
                } else {
                    [0.; 3]
                },
                exponent: s.specular_exponent,
                cone_cosine: s.limiting_cone_angle.map(|deg| deg.to_radians().cos()),
            }
        }
    }
}
