//! Pick authored geometry on the central viewing ray. Defocus changes coverage
//! but leaves the editing position of a feature fixed.
use super::{
    Element, attach, elements,
    moment::Moment,
    pick::{PickArea, Picker},
    sight::Sight,
};
use anyhow::{Result, ensure};
use nothing_format::ncf::perspective::{Camera, PlanePose, rotation_axes};
use nothing_picture::{Bounds, Curve, Outline, Pen, Place, Point, Rule};

pub(super) struct Projection {
    pub(super) forward: Sight,
    back: Sight,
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
        // The image of T + u*local.x + v*local.y. The last row gives axial depth.
        let columns = [u, v, t];
        let forward = Sight::new([
            columns.map(|a| g * a[0] - cx * a[2]),
            columns.map(|a| g * a[1] - cy * a[2]),
            columns.map(|a| -a[2]),
        ]);
        let dx = n[0] / (g * constant);
        let dy = n[1] / (g * constant);
        Some(Self {
            back: forward.back()?,
            forward,
            reciprocal_depth: [dx, dy, -n[2] / constant - cx * dx - cy * dy],
        })
    }

    /// One over how far ahead the plane is at a point of the picture.
    fn depth_at(&self, [x, y]: Point) -> f64 {
        let [dx, dy, c] = self.reciprocal_depth;
        dx * x + dy * y + c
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
                let there = self.back.at(*p).filter(|_| (min..=max).contains(&inv));
                Ok(there.map(|at| (inv, PickArea::Point(at))))
            }
            PickArea::Region(_) => {
                // Inverse depth is affine in picture coordinates. Restrict the
                // marquee before the inverse map so it cannot cross the horizon.
                let mut poly = Bounds::of(viewport).corners().to_vec();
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
                            clipped.push(Curve::line(a, b).at(da / (da - db)));
                        }
                    }
                    poly = clipped;
                }
                if poly.len() < 3 {
                    return Ok(None);
                }
                let mut pen = Pen::default();
                pen.polygon(poly);
                let window = Outline::Trace(pen.finish(Rule::NonZero));
                let Some(PickArea::Region(region)) = area.clipped(&window) else {
                    return Ok(None);
                };
                let inv = self.depth_at(region.around(&Place::HERE).middle());
                let region = self.on_plane(&region);
                ensure!(region.is_finite(), "pick region exceeds native coordinates");
                Ok(Some((inv, PickArea::Region(region))))
            }
        }
    }

    /// What of the plane shows inside of an outline in the picture.
    fn on_plane(&self, region: &Outline) -> Outline {
        let mut pen = Pen::default();
        for contour in region.contours() {
            // What is curved stays so only as many short lines.
            let points = contour.curves.iter().flat_map(|curve| {
                let steps = if curve.is_line() {
                    1
                } else {
                    curve.steps(0.01)
                };
                (0..steps).map(move |step| curve.at(step as f64 / steps as f64))
            });
            pen.polygon(points.filter_map(|at| self.back.at(at)));
        }
        Outline::Trace(pen.finish(region.rule()))
    }
}

pub(super) fn pick(
    picker: &mut Picker,
    ctx: &Moment<'_>,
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
