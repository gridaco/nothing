//! How far away something can stand and still show at a point.
use super::{
    Point, Spot,
    inside::{Curve, halves},
};
use crate::{Lens, Plane, Pose};

/// A Gaussian reads this many deviations far. The number stands here once more
/// because what this says checks those that paint.
const DEVIATIONS: f64 = 3.;

/// An ellipse around a point. The numbers are `x x`, `x y` and `y y`, each
/// added up over two radii of it that stand at right angles at first. All zero
/// is the point alone.
#[derive(Clone, Copy, Default)]
pub(super) struct Reach([f64; 3]);

impl Reach {
    pub(super) fn is_point(self) -> bool {
        let [across, _, down] = self.0;
        !(across > 0. && down > 0.)
    }

    /// After one more Gaussian. The squares of two that follow each other add
    /// up.
    pub(super) fn softened(self, sigma: f32) -> Self {
        let radius = DEVIATIONS * f64::from(sigma);
        self.and([[radius, 0.], [0., radius]])
    }

    /// Together with an ellipse that has these radii.
    fn and(self, radii: [Point; 2]) -> Self {
        let sum = |a: usize, b: usize| radii.iter().map(|radius| radius[a] * radius[b]).sum();
        let more: [f64; 3] = [sum(0, 0), sum(0, 1), sum(1, 1)];
        Self([0, 1, 2].map(|n| self.0[n] + more[n]))
    }

    /// In other units. `along` turns and stretches a way, and doesn't move it.
    pub(super) fn mapped(self, along: impl Fn(Point) -> Point) -> Self {
        Self([0.; 3]).and(self.radii().map(along))
    }

    /// Two of its radii that describe it.
    fn radii(self) -> [Point; 2] {
        let [across, both, down] = self.0;
        if self.is_point() {
            return [[0.; 2]; 2];
        }
        let wide = across.sqrt();
        let slant = both / wide;
        [
            [wide, slant],
            [0., (down - slant * slant).max(down * 1e-12).sqrt()],
        ]
    }

    /// The sides of the box around it.
    pub(super) fn size(self) -> Point {
        let [across, _, down] = self.0;
        [across, down].map(|square| 2. * square.max(0.).sqrt())
    }

    /// Points all over it.
    pub(super) fn spread(self, at: Point) -> Vec<Point> {
        if self.is_point() {
            return vec![at];
        }
        let [a, b] = self.radii();
        let steps = || (-2..=2).map(|step| f64::from(step) / 2.);
        let all = steps().flat_map(|u| steps().map(move |v| [u, v]));
        let inside = all.filter(|[u, v]| u * u + v * v <= 1.);
        inside
            .map(|[u, v]| [0, 1].map(|axis| at[axis] + u * a[axis] + v * b[axis]))
            .collect()
    }

    /// Whether a curve comes so near to a point. All weights are above zero, so
    /// the curve stays between its points.
    pub(super) fn meets(self, curve: Curve<'_>, at: Point) -> bool {
        // In radii of the ellipse. What is left of a curve then is a point.
        const SMALL: f64 = 1e-3;
        if self.is_point() {
            return false;
        }
        // Where the ellipse is a circle around zero with a radius of one.
        let [[wide, slant], [_, high]] = self.radii();
        let round = |[x, y, weight]: &[f64; 3]| {
            let x = (x - at[0] * weight) / wide;
            [x, (y - at[1] * weight - slant * x) / high, *weight]
        };
        let mut parts = vec![curve.iter().map(round).collect::<Vec<_>>()];
        while let Some(curve) = parts.pop() {
            let points = || curve.iter().map(|[x, y, weight]| [x / weight, y / weight]);
            let ends = |axis: usize| {
                points().fold([f64::INFINITY, f64::NEG_INFINITY], |[min, max], point| {
                    [min.min(point[axis]), max.max(point[axis])]
                })
            };
            let ends = [ends(0), ends(1)];
            let [x, y] = ends.map(|[min, max]| min.max(-max).max(0.));
            // The box around the curve is too far away.
            if x.hypot(y) > 1. {
                continue;
            }
            if [points().next(), points().next_back()]
                .into_iter()
                .flatten()
                .any(|[x, y]| x.hypot(y) <= 1.)
            {
                return true;
            }
            if ends.iter().any(|[min, max]| max - min > SMALL) {
                let (left, right) = halves(curve);
                parts.extend([left, right]);
            }
        }
        false
    }
}

impl Lens {
    /// What a plane shows at a spot that is measured from the middle of the
    /// scene, and how far ahead that is. The light through the middle of the
    /// opening says where. The rest of it says how much around that counts.
    pub(super) fn meets(&self, plane: &Plane, spot: Spot) -> Option<(Spot, f64)> {
        let middle = [0.; 2];
        let light = |at: Point, through: Point| self.light(&plane.pose, at, through);
        let ([x, y], ahead) = light(spot.sample.edges, middle)?;
        let from = |at: Point, through: Point| {
            light(at, through).map_or([0.; 2], |(end, _)| [end[0] - x, end[1] - y])
        };
        let [edges, colors] = [spot.sample.edges, spot.sample.colors];
        let along = |[across, down]: Point| from([edges[0] + across, edges[1] + down], middle);
        let mut there = spot;
        there.sample.edges = [x, y];
        there.sample.colors = light(colors, middle)?.0;
        there.sample.pixel = spot.sample.pixel.map(along);
        there.reach = spot.reach.mapped(along);
        if self.radius > 0. {
            let opening = [[self.radius, 0.], [0., self.radius]];
            there.reach = there.reach.and(opening.map(|through| from(edges, through)));
        }
        Some((there.known()?, ahead))
    }

    /// Where the light comes from that passes the opening at one point and
    /// lands at another one, measured from the middle of the scene: the point
    /// of the plane and how far ahead it is.
    fn light(&self, pose: &Pose, at: Point, through: Point) -> Option<(Point, f64)> {
        let [right, lower, front] = self.pose.axes;
        // How far it goes to the side with every unit ahead.
        let slope = [0, 1].map(|axis| {
            let bend = through[axis] / self.focus;
            at[axis] / self.projection - if through[axis] == 0. { 0. } else { bend }
        });
        let way = |[x, y]: Point, ahead: f64| {
            [0, 1, 2].map(|n| x * right[n] + y * lower[n] - ahead * front[n])
        };
        let start = way(through, 0.);
        let start = [0, 1, 2].map(|n| start[n] + self.pose.position[n] - pose.position[n]);
        let step = way(slope, 1.);
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let [across, down, facing] = pose.axes;
        let ahead = -dot(start, facing) / dot(step, facing);
        let hit = [0, 1, 2].map(|n| start[n] + step[n] * ahead);
        let seen = (self.near..=self.far).contains(&ahead);
        seen.then(|| ([dot(hit, across), dot(hit, down)], ahead))
    }
}
