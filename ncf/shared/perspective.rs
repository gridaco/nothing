//! Fixed-framing perspective projection of planar, premultiplied sRGB artwork.
//! Both NCF readers use the same optical reference. Coordinates here are in scene units.
use std::sync::OnceLock;

type Vec3 = [f64; 3];

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub position: Vec3,
    /// Degrees about x, y and z (roll), applied in that order.
    pub rotation: Vec3,
    pub focal_length_mm: f64,
    pub sensor_width_mm: f64,
    pub f_stop: f64,
    pub focus_distance: f64,
    pub meters_per_unit: f64,
    pub clip_near: f64,
    pub clip_far: f64,
}

impl Camera {
    pub fn validate(&self) -> Result<(), String> {
        for (name, value) in [
            ("focal-length-mm", self.focal_length_mm),
            ("sensor-width-mm", self.sensor_width_mm),
            ("focus-distance", self.focus_distance),
            ("meters-per-unit", self.meters_per_unit),
            ("clip-near", self.clip_near),
            ("clip-far", self.clip_far),
        ] {
            if !value.is_finite() || value <= 0.0 {
                return Err(format!("{name} must be positive and finite"));
            }
        }
        if self.clip_far <= self.clip_near {
            return Err("clip-far must exceed clip-near".into());
        }
        if !self.f_stop.is_finite() || self.f_stop < 0.0 {
            return Err("f-stop must be finite and nonnegative".into());
        }
        if !self
            .position
            .iter()
            .chain(&self.rotation)
            .all(|v| v.is_finite())
        {
            return Err("camera pose must be finite".into());
        }
        if !self.aperture_radius().is_finite() {
            return Err("lens aperture exceeds the representable scene range".into());
        }
        Ok(())
    }

    pub fn aperture_radius(&self) -> f64 {
        if self.f_stop == 0.0 {
            0.0
        } else {
            self.focal_length_mm / (2000.0 * self.meters_per_unit * self.f_stop)
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PlanePose {
    pub translation: Vec3,
    pub rotation: Vec3,
}

pub struct Texture {
    pub origin: [f64; 2],
    pub pixels_per_unit: f64,
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

pub struct Plane {
    pub pose: PlanePose,
    pub texture: Texture,
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// Columns of Rz * Ry * Rx, i.e. the world directions of the three local axes.
pub fn rotation_axes(angles: Vec3) -> [Vec3; 3] {
    let [(sx, cx), (sy, cy), (sz, cz)] = angles.map(|a| a.to_radians().sin_cos());
    [
        [cz * cy, sz * cy, -sy],
        [cz * sy * sx - sz * cx, sz * sy * sx + cz * cx, cy * sx],
        [cz * sy * cx + sz * sx, sz * sy * cx - cz * sx, cy * cx],
    ]
}

// Symmetric, equal-area pairs on a disk. The fixed pattern gives the same
// answer on a seek, and its zero centroid preserves the chief ray.
pub fn pupil(radius: f64) -> Vec<[f64; 2]> {
    if radius == 0.0 {
        return vec![[0.0, 0.0]];
    }
    const PAIRS: usize = 16;
    let golden_angle = std::f64::consts::PI * (3.0 - 5.0_f64.sqrt());
    (0..PAIRS)
        .flat_map(|i| {
            let r = radius * ((i as f64 + 0.5) / PAIRS as f64).sqrt();
            let (s, c) = (i as f64 * golden_angle).sin_cos();
            [[r * c, r * s], [-r * c, -r * s]]
        })
        .collect()
}

impl Texture {
    fn texel(&self, x: isize, y: isize) -> [f32; 4] {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            return [0.0; 4];
        }
        let index = 4 * (y as usize * self.width + x as usize);
        std::array::from_fn(|i| self.rgba[index + i] as f32 / 255.0)
    }

    fn sample(&self, u: f64, v: f64) -> Option<[f32; 4]> {
        let x = (u - self.origin[0]) * self.pixels_per_unit - 0.5;
        let y = (v - self.origin[1]) * self.pixels_per_unit - 0.5;
        if !(x > -1.0 && x < self.width as f64 && y > -1.0 && y < self.height as f64) {
            return None;
        }
        let (x0, y0) = (x.floor() as isize, y.floor() as isize);
        let (fx, fy) = ((x - x0 as f64) as f32, (y - y0 as f64) as f32);
        let [a, b, c, d] = [
            self.texel(x0, y0),
            self.texel(x0 + 1, y0),
            self.texel(x0, y0 + 1),
            self.texel(x0 + 1, y0 + 1),
        ];
        if a[3] + b[3] + c[3] + d[3] == 0.0 {
            return None;
        }
        Some(std::array::from_fn(|i| {
            (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy
        }))
    }
}

struct RayPlane<'a> {
    texture: &'a Texture,
    // Pupil origin relative to plane origin, expressed in the plane basis.
    origin: Vec3,
    // Directions in camera coordinates expressed by each plane basis axis.
    axes: [Vec3; 3],
    // Constant term of dot(axis, ray_direction), for this pupil sample.
    offset: Vec3,
}

impl RayPlane<'_> {
    fn hit(&self, x: f64, y: f64, camera: &Camera) -> Option<(f64, [f32; 4])> {
        let slope = |i: usize| self.axes[i][0] * x + self.axes[i][1] * y + self.offset[i];
        let d = -self.origin[2] / slope(2);
        if !(d >= camera.clip_near && d <= camera.clip_far) {
            return None;
        }
        self.texture
            .sample(self.origin[0] + d * slope(0), self.origin[1] + d * slope(1))
            .map(|color| (d, color))
    }
}

fn over(front: [f32; 4], back: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|i| front[i] + back[i] * (1.0 - front[3]))
}

// A lookup with linear interpolation avoids transcendental functions per pupil ray.
fn transfer(v: f32, table: &[f32; 4097]) -> f32 {
    let index = v.clamp(0.0, 1.0) * 4096.0;
    let i = index as usize;
    if i == 4096 {
        return table[i];
    }
    table[i] + (table[i + 1] - table[i]) * (index - i as f32)
}

struct Transfer {
    linear: [f32; 4097],
    encoded: [f32; 4097],
}
fn transfers() -> &'static Transfer {
    static TABLE: OnceLock<Transfer> = OnceLock::new();
    TABLE.get_or_init(|| Transfer {
        linear: std::array::from_fn(|i| {
            let x = i as f32 / 4096.;
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        }),
        encoded: std::array::from_fn(|i| {
            let x = i as f32 / 4096.;
            if x <= 0.0031308 {
                12.92 * x
            } else {
                1.055 * x.powf(1. / 2.4) - 0.055
            }
        }),
    })
}

fn rgba_len(width: usize, height: usize) -> Option<usize> {
    width.checked_mul(height)?.checked_mul(4)
}

/// Resolve visible paint along each aperture ray before integrating light.
/// The returned bytes have the same premultiplied encoded representation as the textures.
pub fn render(
    camera: &Camera,
    viewport: [f64; 2],
    size: [usize; 2],
    planes: &[Plane],
    background: [u8; 4],
) -> Result<Vec<u8>, String> {
    camera.validate()?;
    if !viewport.iter().all(|v| v.is_finite() && *v > 0.0) || size.contains(&0) {
        return Err("perspective viewport must have positive dimensions".into());
    }
    let view = rotation_axes(camera.rotation);
    let mut rays = Vec::new();
    for [ax, ay] in pupil(camera.aperture_radius()) {
        let origin = [ax, ay, 0.0];
        let mut surfaces = Vec::with_capacity(planes.len());
        for p in planes {
            let t = &p.texture;
            if rgba_len(t.width, t.height) != Some(t.rgba.len())
                || !t.pixels_per_unit.is_finite()
                || t.pixels_per_unit <= 0.0
                || !t
                    .origin
                    .iter()
                    .chain(&p.pose.translation)
                    .chain(&p.pose.rotation)
                    .all(|v| v.is_finite())
            {
                return Err("invalid perspective plane texture or pose".into());
            }
            if t.width == 0 || t.height == 0 {
                continue;
            }
            let to_view = |v| view.map(|axis| dot(axis, v));
            let axes = rotation_axes(p.pose.rotation).map(to_view);
            let local = sub(origin, to_view(sub(p.pose.translation, camera.position)));
            let dir = [
                -ax / camera.focus_distance,
                -ay / camera.focus_distance,
                -1.0,
            ];
            surfaces.push(RayPlane {
                texture: t,
                origin: axes.map(|a| dot(a, local)),
                axes,
                offset: axes.map(|a| dot(a, dir)),
            });
        }
        rays.push(surfaces);
    }
    let len = rgba_len(size[0], size[1]).ok_or("perspective output dimensions overflow")?;
    let mut output = Vec::new();
    output
        .try_reserve_exact(len)
        .map_err(|_| "perspective output allocation failed")?;
    output.resize(len, 0);
    let g = viewport[0] * (camera.focal_length_mm / camera.sensor_width_mm);
    if !g.is_finite() || g <= 0.0 {
        return Err("unrepresentable perspective projection".into());
    }
    let step = [
        viewport[0] / size[0] as f64 / g,
        viewport[1] / size[1] as f64 / g,
    ];
    let base = background.map(|v| v as f32 / 255.0);
    let transfer_fn = transfers();
    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(12);
    let band = size[1].div_ceil(workers);
    let row_bytes = 4 * size[0];
    std::thread::scope(|scope| {
        for (n, chunk) in output.chunks_mut(band * row_bytes).enumerate() {
            let rays = &rays;
            scope.spawn(move || {
                let mut hits = Vec::with_capacity(planes.len());
                for (j, row) in chunk.chunks_mut(row_bytes).enumerate() {
                    let y =
                        (n as f64 * band as f64 + j as f64 + 0.5 - size[1] as f64 * 0.5) * step[1];
                    for (i, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        let x = (i as f64 + 0.5 - size[0] as f64 * 0.5) * step[0];
                        let mut sum = [0.0f32; 4];
                        for surfaces in rays {
                            let mut color = base;
                            if let [plane] = surfaces.as_slice() {
                                if let Some((_, front)) = plane.hit(x, y, camera) {
                                    color = over(front, base);
                                }
                            } else {
                                hits.clear();
                                hits.extend(surfaces.iter().enumerate().filter_map(
                                    |(order, plane)| {
                                        plane.hit(x, y, camera).map(|(d, c)| (d, order, c))
                                    },
                                ));
                                hits.sort_unstable_by(|a, b| {
                                    b.0.total_cmp(&a.0).then(a.1.cmp(&b.1))
                                });
                                for &(_, _, front) in &hits {
                                    color = over(front, color);
                                }
                            }
                            if rays.len() == 1 {
                                pixel.copy_from_slice(
                                    &color.map(|c| (c.clamp(0., 1.) * 255.).round() as u8),
                                );
                                break;
                            }
                            let alpha = color[3];
                            if alpha > 0.0 {
                                for c in 0..3 {
                                    sum[c] +=
                                        transfer(color[c] / alpha, &transfer_fn.linear) * alpha;
                                }
                                sum[3] += alpha;
                            }
                        }
                        if rays.len() > 1 && sum[3] > 0.0 {
                            let a = sum[3] / rays.len() as f32;
                            for c in 0..3 {
                                pixel[c] =
                                    (transfer(sum[c] / sum[3], &transfer_fn.encoded) * a * 255.)
                                        .round() as u8;
                            }
                            pixel[3] = (a * 255.).round() as u8;
                        }
                    }
                }
            });
        }
    });
    Ok(output)
}
