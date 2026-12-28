//! The color of an ink or an image at a point, and how strong a mark is there.
use super::{NOTHING, Point, Samples, Shade, Spot, share};
use crate::{
    Alpha, Bent, Color, ColorSpace, Curve, Fill, Format, Gradient, Mark, Mesh, Pixels, Ramp,
    Spread, Stop, Tone,
};

pub(super) fn weighed(color: &Color) -> Shade {
    let alpha = f64::from(color.alpha);
    let part = |part: f32| f64::from(part) * alpha;
    [part(color.red), part(color.green), part(color.blue), alpha]
}

impl Fill {
    pub(super) fn at(&self, spot: Spot, samples: &mut Samples) -> Shade {
        match self {
            Self::Color(color) => weighed(color),
            Self::Gradient(gradient) => spot
                .stand(&gradient.place)
                .map_or(NOTHING, |spot| gradient.around(spot)),
            Self::Image(image) => spot.stand(&image.place).map_or(NOTHING, |spot| {
                samples
                    .color(
                        &image.source,
                        spot.sample.colors,
                        spot.size([1.; 2]),
                        image.sampling,
                        image.edge,
                    )
                    .map(|part| part * f64::from(image.opacity))
            }),
        }
    }
}

pub(super) fn light(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

pub(super) fn stored(v: f64) -> f64 {
    if v <= 0.0031308 {
        12.92 * v
    } else {
        1.055 * v.powf(1. / 2.4) - 0.055
    }
}

impl Gradient {
    /// Average the straight channels over a full period of the ramp,
    /// including the constant lengths before and after the outside stops.
    /// This is the limiting color of a repeating ramp of vanishing length.
    pub fn mean_color(&self) -> Color {
        let channel = |get: fn(&Color) -> f32, linear: bool| {
            let mut total = 0.;
            let mut length = 0.;
            let mut last = f64::from(get(&self.stops[0].color));
            for stop in self.stops.iter() {
                let next = f64::from(get(&stop.color));
                let at = f64::from(stop.at);
                let mean = if linear && last != next {
                    // Integrate the sRGB transfer function along the
                    // straight segment in linear light.
                    let integral = |x: f64| {
                        let bend = 0.0031308;
                        let a = x.min(bend);
                        let power = 1. + 1. / 2.4;
                        6.46 * a * a + 1.055 * (x.powf(power) - a.powf(power)) / power
                            - 0.055 * (x - a)
                    };
                    let [a, b] = [last, next].map(light);
                    (integral(b) - integral(a)) / (b - a)
                } else {
                    (last + next) * 0.5
                };
                total += (at - length) * mean;
                length = at;
                last = next;
            }
            (total + (1. - length) * last) as f32
        };
        let linear = self.space == ColorSpace::Linear;
        Color {
            red: channel(|c| c.red, linear),
            green: channel(|c| c.green, linear),
            blue: channel(|c| c.blue, linear),
            alpha: channel(|c| c.alpha, false),
        }
    }

    /// The average of points all over the reach.
    fn around(&self, spot: Spot) -> Shade {
        let points = spot.reach.spread(spot.sample.colors);
        let part = 1. / points.len() as f64;
        (points.into_iter()).fold(NOTHING, |sum, point| {
            let color = self.at(point);
            [0, 1, 2, 3].map(|n| sum[n] + color[n] * part)
        })
    }

    fn at(&self, [x, y]: Point) -> Shade {
        let from = |center: [f32; 2]| [x - f64::from(center[0]), y - f64::from(center[1])];
        let t = match self.ramp {
            Ramp::Linear { from: start, to } => {
                let [dx, dy] = [0, 1].map(|axis| f64::from(to[axis]) - f64::from(start[axis]));
                let [x, y] = from(start);
                (x * dx + y * dy) / (dx * dx + dy * dy)
            }
            Ramp::Radial { center, radius } => {
                let [x, y] = from(center);
                x.hypot(y) / f64::from(radius)
            }
            Ramp::TwoCircle {
                focus,
                start_radius,
                center,
                radius,
            } => {
                let [x, y] = from(focus);
                let [dx, dy] = [0, 1].map(|n| f64::from(center[n]) - f64::from(focus[n]));
                let r = f64::from(start_radius);
                let dr = f64::from(radius) - r;
                // |p - t * delta|² = (r + t * dr)².
                let a = dx * dx + dy * dy - dr * dr;
                let b = x * dx + y * dy + r * dr;
                let c = x * x + y * y - r * r;
                let disc = b * b - a * c;
                if disc < 0. {
                    return NOTHING;
                }
                if a == 0. {
                    if b == 0. {
                        if c <= 0. { 0. } else { 1. }
                    } else {
                        let t = c / (2. * b);
                        if r + t * dr < 0. {
                            return NOTHING;
                        }
                        t
                    }
                } else {
                    let t = (b + disc.sqrt().copysign(a)) / a;
                    if r + t * dr >= 0. {
                        t
                    } else {
                        let t = (b - disc.sqrt().copysign(a)) / a;
                        if r + t * dr < 0. {
                            return NOTHING;
                        }
                        t
                    }
                }
            }
            Ramp::Sweep { center } => {
                let [x, y] = from(center);
                (y.atan2(x) / std::f64::consts::TAU).rem_euclid(1.)
            }
            Ramp::Diamond { center, radii } => {
                let [x, y] = from(center);
                x.abs() / f64::from(radii[0]) + y.abs() / f64::from(radii[1])
            }
        };
        let t = match self.spread {
            Spread::Pad => t,
            Spread::Repeat => t.rem_euclid(1.),
            Spread::Reflect => 1. - (t.rem_euclid(2.) - 1.).abs(),
        };
        let after = self.stops.iter().position(|stop| f64::from(stop.at) > t);
        let mix = |last: &Stop, next: &Stop| {
            let share = (t - f64::from(last.at)) / (f64::from(next.at) - f64::from(last.at));
            let part = |of: fn(&Color) -> f32| {
                let [last, next] = [last, next].map(|stop| f64::from(of(&stop.color)));
                last + (next - last) * share
            };
            let channel = |get: fn(&Color) -> f32| match self.space {
                ColorSpace::Srgb => part(get),
                ColorSpace::Linear => {
                    let [a, b] = [last, next].map(|stop| light(f64::from(get(&stop.color))));
                    stored(a + (b - a) * share)
                }
            };
            let alpha = part(|color| color.alpha);
            [
                channel(|color| color.red) * alpha,
                channel(|color| color.green) * alpha,
                channel(|color| color.blue) * alpha,
                alpha,
            ]
        };
        match (after, self.stops.first(), self.stops.last()) {
            (Some(0), Some(first), _) => weighed(&first.color),
            (Some(next), ..) => mix(&self.stops[next - 1], &self.stops[next]),
            (None, _, Some(last)) => weighed(&last.color),
            _ => NOTHING,
        }
    }
}

impl Pixels {
    /// The average of all pixels that a box around a point covers, or the
    /// nearest ones if it covers none. A box as large as a pixel changes evenly
    /// from one to the next.
    pub(super) fn color(&self, at: Point, size: [f64; 2]) -> Shade {
        let axis = |axis: usize| {
            let last = f64::from(self.size()[axis].saturating_sub(1));
            let low = (at[axis] - size[axis] / 2.).clamp(0., last);
            let high = (at[axis] + size[axis] / 2.).clamp(1., last + 1.);
            let covered = |start: f64| high.min(start + 1.) - low.max(start);
            let all = low as usize..high.ceil() as usize;
            let parts = all.map(|start| (start, covered(start as f64) / (high - low)));
            parts.collect::<Vec<_>>()
        };
        let (rows, columns) = (axis(1), axis(0));
        let mut color = NOTHING;
        for (y, down) in rows {
            for &(x, across) in &columns {
                let Some(pixel) = self.stored([x, y]) else {
                    continue;
                };
                let stored = pixel.map(|byte| f64::from(byte) / 255.);
                let alpha = match self.format() {
                    Format::Color(Alpha::Straight) => stored[3],
                    _ => 1.,
                };
                for (n, part) in color.iter_mut().enumerate() {
                    let weight = if n < 3 { alpha } else { 1. };
                    *part += stored[n] * weight * across * down;
                }
            }
        }
        color
    }
}

impl Mark {
    /// How strong its ink is.
    pub(super) fn at(&self, spot: Spot) -> f64 {
        match &self.tone {
            Tone::Scattered {
                artwork,
                copies,
                overlap,
            } if spot.reach.is_point() => copies.iter().fold(0., |tone, place| {
                let copy = spot.stand(place);
                let copy = copy.map_or(0., |spot| artwork.coverage(spot.sample.edges));
                overlap.combine(tone, copy)
            }) as f64,
            // As if the artwork were solid. How it is bent is the painter's.
            _ => share(spot.sees(&self.footprint)),
        }
    }
}

impl Mesh {
    /// The last triangle that a spot sees.
    pub(super) fn triangle(&self, spot: Spot) -> Option<[usize; 3]> {
        let at = spot.sample.edges;
        let triangles = self.grid().triangles().iter().rev().copied();
        let holds = |corners: &[usize; 3]| {
            (self.along(corners, at)).is_some_and(|[u, v]| u >= 0. && v >= 0. && u + v <= 1.)
        };
        let near = |corners: &[usize; 3]| {
            let solid = self.along(corners, at).is_some();
            let corners = corners.map(|corner| self.points()[corner]);
            let sides = [[0, 1], [1, 2], [2, 0]].map(|side| side.map(|n| corners[n]));
            solid && (sides.iter()).any(|&[a, b]| spot.reach.meets(&Curve::line(a, b), at))
        };
        (triangles.clone().find(holds)).or_else(|| triangles.clone().find(near))
    }

    /// How far along the first and the second side of a triangle a point is.
    fn along(&self, corners: &[usize; 3], at: Point) -> Option<Point> {
        let [a, b, c] = corners.map(|corner| self.points()[corner]);
        let [b, c, at] = [b, c, at].map(|point| [point[0] - a[0], point[1] - a[1]]);
        let cross = |a: Point, b: Point| a[0] * b[1] - a[1] * b[0];
        let area = cross(b, c);
        (area != 0.).then(|| [cross(at, c) / area, cross(b, at) / area])
    }
}

impl Bent {
    pub(super) fn at(&self, spot: Spot, samples: &mut Samples) -> Shade {
        let Some(triangle) = self.mesh.triangle(spot) else {
            return NOTHING;
        };
        let [a, b, c] = triangle.map(|corner| self.mesh.grid().rest()[corner]);
        let on_image = |at: Point| {
            let [u, v] = self.mesh.along(&triangle, at).unwrap_or_default();
            [0, 1].map(|axis| a[axis] + (b[axis] - a[axis]) * u + (c[axis] - a[axis]) * v)
        };
        let zero = on_image([0.; 2]);
        let along = |at: Point| {
            let end = on_image(at);
            [end[0] - zero[0], end[1] - zero[1]]
        };
        let size = spot.reach.mapped(along).size();
        let size = size.map(|side| side.max(1.));
        samples.color(
            &self.image,
            on_image(spot.sample.colors),
            size,
            crate::Sampling::Bilinear,
            crate::Edge::Clamp,
        )
    }
}
