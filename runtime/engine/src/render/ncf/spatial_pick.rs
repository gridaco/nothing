//! Pick authored geometry on the central viewing ray. Defocus changes coverage
//! but leaves the editing position of a feature fixed.
use super::{
    Element, Matrix, PickArea, Picker, PictureContext, Point, Result, SkPath, attach, elements,
};
use nothing_format::ncf::perspective::{Camera, PlanePose, rotation_axes};

pub(super) struct Projection {
    #[cfg(feature = "host-audio")]
    pub(super) forward: Matrix,
    inverse: Matrix,
    reciprocal_depth: [f64; 3],
}

impl Projection {
    pub(super) fn new(camera: &Camera, viewport: [f64; 2], pose: PlanePose) -> Option<Self> {
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let basis = rotation_axes(camera.rotation);
        let view = |v| basis.map(|axis| dot(v, axis));
        let t = view(std::array::from_fn(|i| {
            pose.translation[i] - camera.position[i]
        }));
        let [u, v, n] = rotation_axes(pose.rotation).map(view);
        let [cx, cy] = viewport.map(|v| v * 0.5);
        let g = viewport[0] * camera.focal_length_mm / camera.sensor_width_mm;
        let constant = dot(n, t);
        if constant == 0.0 {
            return None;
        }
        // Homogeneous image of T + u*local.x + v*local.y. The last row
        // gives axial depth. Invert only after constructing all three rows.
        let mut matrix = Matrix::new_identity();
        let columns = [u, v, t];
        let entries = std::array::from_fn(|i| {
            let a = columns[i % 3];
            (match i / 3 {
                0 => g * a[0] - cx * a[2],
                1 => g * a[1] - cy * a[2],
                _ => -a[2],
            }) as f32
        });
        matrix.set_9(&entries);
        let dx = n[0] / (g * constant);
        let dy = n[1] / (g * constant);
        Some(Self {
            inverse: matrix.invert()?,
            #[cfg(feature = "host-audio")]
            forward: matrix,
            reciprocal_depth: [dx, dy, -n[2] / constant - cx * dx - cy * dy],
        })
    }
    fn depth_at(&self, p: Point) -> f64 {
        let [dx, dy, c] = self.reciprocal_depth;
        dx * f64::from(p.x) + dy * f64::from(p.y) + c
    }

    fn local_query(
        &self,
        area: &PickArea,
        camera: &Camera,
        viewport: [f64; 2],
    ) -> Result<Option<(f64, PickArea)>> {
        let min = camera.clip_far.recip();
        let max = camera.clip_near.recip();
        match area {
            PickArea::Point(p) => {
                let inv = self.depth_at(*p);
                Ok((min..=max)
                    .contains(&inv)
                    .then(|| (inv, PickArea::Point(self.inverse.map_point(*p)))))
            }
            PickArea::Region(_) => {
                // Inverse depth is affine in picture coordinates. Restrict the
                // marquee before the inverse map so it cannot cross the horizon.
                let [w, h] = viewport.map(|v| v as f32);
                let mut poly = vec![
                    Point::new(0., 0.),
                    Point::new(w, 0.),
                    Point::new(w, h),
                    Point::new(0., h),
                ];
                for (bound, sign) in [(min, 1.), (max, -1.)] {
                    let mut clipped = Vec::new();
                    for i in 0..poly.len() {
                        let a = poly[i];
                        let b = poly[(i + 1) % poly.len()];
                        let da = (self.depth_at(a) - bound) * sign;
                        let db = (self.depth_at(b) - bound) * sign;
                        if da >= 0. {
                            clipped.push(a);
                        }
                        if (da < 0.) != (db < 0.) {
                            clipped.push(a + (b - a) * (da / (da - db)) as f32);
                        }
                    }
                    poly = clipped;
                }
                if poly.len() < 3 {
                    return Ok(None);
                }
                let Some(clipped) = area.clipped(&SkPath::polygon(&poly, true, None, None)) else {
                    return Ok(None);
                };
                let PickArea::Region(region) = &clipped else {
                    unreachable!()
                };
                let inv = self.depth_at(region.bounds().center());
                Ok(Some((inv, clipped.mapped(&self.inverse)?)))
            }
        }
    }
}

pub(super) fn pick(
    picker: &mut Picker,
    ctx: &PictureContext<'_>,
    root: Element<'_, '_>,
    area: &PickArea,
) -> Result<()> {
    let Some(camera) = ctx.sample.perspective_camera(root, ctx.viewport)? else {
        return Ok(());
    };
    let mut planes = Vec::new();
    for (index, plane) in elements(root)
        .enumerate()
        .filter(|(_, node)| node.has_tag_name("plane"))
    {
        let pose = ctx.sample.plane_pose(plane)?;
        if let Some(view) = Projection::new(&camera, ctx.viewport, pose)
            && let Some((inv, area)) = view.local_query(area, &camera, ctx.viewport)?
        {
            planes.push((inv, index, plane, area));
        }
    }
    planes.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)));
    let host = attach::Host::plane();
    let ctx = ctx.with_host(&host);
    for (_, index, plane, local) in planes {
        picker.path.push(index);
        picker.children(&ctx, plane, &local, |_| true)?;
        picker.path.pop();
        if picker.finished() {
            break;
        }
    }
    Ok(())
}
