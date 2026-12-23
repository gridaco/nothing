use crate::Items;

type Point = [f64; 3];

/// Planes in space, as a camera sees them.
///
/// Space is measured in scene units, with x to the right, y down and z toward
/// the viewer. What a ray through the lens meets nearer to the camera covers
/// what it meets farther away, so planes can cross. Of two planes at the same
/// distance the later one covers the earlier one. All distances run straight
/// ahead, the way the camera looks.
#[derive(Clone, Debug, PartialEq)]
pub struct Space {
    pub lens: Lens,
    /// Every plane that the camera can see, in file order.
    pub planes: Vec<Plane>,
}

/// How something is held in space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// Where its zero point stands, in scene units.
    pub position: [f64; 3],
    /// Which way its right side, its lower side and its front point. Each has
    /// length one, and they stand at right angles.
    pub axes: [[f64; 3]; 3],
}

impl Pose {
    /// Not turned.
    pub fn at(position: [f64; 3]) -> Self {
        Self {
            position,
            axes: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
        }
    }
}

/// Where the camera is and how its lens draws. All lengths are scene units.
///
/// What is `x` to the side and `d` ahead lands `x / d * projection` beside the
/// middle of the scene. Light reaches a point of the picture through the whole
/// opening, a flat disk, and all its rays meet at `focus`. What one ray meets
/// mixes as stored colors, like anything else. The rays are averaged as light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    /// Its zero point is the middle of the opening. Unturned it looks straight
    /// at the scene, against z, so its front points back to the viewer.
    pub pose: Pose,
    /// How far ahead things are seen in their own size.
    pub projection: f64,
    /// The radius of the opening. Zero draws everything sharp.
    pub radius: f64,
    /// How far ahead things are sharp.
    pub focus: f64,
    /// Nothing nearer is seen.
    pub near: f64,
    /// Nothing farther is seen.
    pub far: f64,
}

/// A flat sheet of artwork that stands in space. It doesn't change when only
/// the camera moves.
#[derive(Clone, Debug, PartialEq)]
pub struct Plane {
    pub pose: Pose,
    pub sheet: Sheet,
    /// In the plane's units, which are as long as scene units.
    pub items: Items,
}

/// The part of a plane that the camera can see, and how finely it has to be
/// painted to look sharp from there. Past its edge it is see-through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheet {
    /// Its top left corner, in the plane's units.
    pub origin: [f64; 2],
    pub pixels_per_unit: f64,
    /// Pixels across and down. Zero when none of the plane's artwork can be
    /// seen. The plane then holds nothing.
    pub size: [u32; 2],
}

impl Lens {
    /// How many units of the picture a unit takes that is so far ahead and
    /// faces the camera.
    pub fn scale(&self, ahead: f64) -> f64 {
        self.projection / ahead.max(self.near)
    }

    /// All light that lands in a box of the picture, measured from the middle
    /// of the scene. `None` if it goes farther than numbers do.
    pub fn view(&self, min: [f64; 2], max: [f64; 2]) -> Option<View> {
        let [right, lower, front] = self.pose.axes;
        let corners = std::array::from_fn(|corner| {
            let ahead = if corner & 4 == 0 { self.near } else { self.far };
            // The disk fits inside a square. What lies between the larger
            // squares around both ends also holds the narrower light at the
            // focus.
            let shift = if self.radius == 0. {
                0.
            } else {
                self.radius * (1. - ahead / self.focus).abs()
            };
            let side = |axis: usize| {
                if corner & (1 << axis) == 0 {
                    ahead * min[axis] / self.projection - shift
                } else {
                    ahead * max[axis] / self.projection + shift
                }
            };
            let (x, y) = (side(0), side(1));
            std::array::from_fn(|axis| x * right[axis] + y * lower[axis] - ahead * front[axis])
        });
        let finite = corners.iter().flatten().all(|n: &f64| n.is_finite());
        finite.then_some(View {
            corners,
            eye: self.pose.position,
            front,
        })
    }
}

/// Everything in space that a part of the picture shows, between the near and
/// the far end of the lens.
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// From the lens, so that numbers stay exact far away from zero.
    corners: [Point; 8],
    eye: Point,
    front: Point,
}

/// The part of a plane that is in view.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    /// Its corners in the plane's units, one after the other around it.
    pub corners: Vec<[f64; 2]>,
    /// How far ahead its nearest point is.
    pub nearest: f64,
    /// How far ahead its farthest point is.
    pub farthest: f64,
}

/// Something is farther away than numbers go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooFar;

impl View {
    /// How far ahead a point of a plane is.
    pub fn ahead(&self, pose: &Pose, point: [f64; 2]) -> f64 {
        let zero = -dot(subtract(pose.position, self.eye), self.front);
        let [u, v, _] = pose.axes.map(|axis| -dot(axis, self.front));
        zero + (u * point[0] + v * point[1])
    }

    /// The part of a plane that is in view. `None` if that is nothing, or a
    /// line.
    pub fn of(&self, pose: &Pose) -> Result<Option<Seen>, TooFar> {
        let [right, lower, front] = pose.axes;
        let center = subtract(pose.position, self.eye);
        let away = self
            .corners
            .map(|corner| dot(subtract(corner, center), front));
        if away.iter().any(|away| !away.is_finite()) {
            return Err(TooFar);
        }
        let mut seen = Seen {
            corners: Vec::new(),
            nearest: f64::INFINITY,
            farthest: f64::NEG_INFINITY,
        };
        for (from, start) in self.corners.into_iter().enumerate() {
            for side in [1, 2, 4] {
                let to = from | side;
                let [a, b] = [away[from], away[to]];
                let crosses = a == 0. || b == 0. || a.is_sign_positive() != b.is_sign_positive();
                if from == to || !crosses {
                    continue;
                }
                let part = if a == 0. { 0. } else { a / (a - b) };
                let end = self.corners[to];
                let hit = [0, 1, 2].map(|axis| start[axis] + part * (end[axis] - start[axis]));
                let ahead = -dot(hit, self.front);
                seen.nearest = seen.nearest.min(ahead);
                seen.farthest = seen.farthest.max(ahead);
                let offset = subtract(hit, center);
                seen.corners
                    .push([right, lower].map(|axis| dot(offset, axis)));
                // Where a whole edge lies on the plane, one of the two other
                // edges finds its second end.
            }
        }
        let [min, max] = seen.bounds();
        if !(0..2).all(|axis| min[axis] < max[axis]) {
            return Ok(None);
        }
        // A box that is cut by a plane has no dents.
        let middle = [0, 1].map(|axis| (min[axis] + max[axis]) / 2.);
        let angle = |[x, y]: &[f64; 2]| (y - middle[1]).atan2(x - middle[0]);
        seen.corners.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
        Ok(Some(seen))
    }
}

impl Seen {
    /// The box around it, in the plane's units.
    pub fn bounds(&self) -> [[f64; 2]; 2] {
        let edge = |pick: fn(f64, f64) -> f64, from: f64| {
            (self.corners.iter()).fold([from; 2], |edge, at| {
                [pick(edge[0], at[0]), pick(edge[1], at[1])]
            })
        };
        [
            edge(f64::min, f64::INFINITY),
            edge(f64::max, f64::NEG_INFINITY),
        ]
    }
}

fn subtract(a: Point, b: Point) -> Point {
    [0, 1, 2].map(|axis| a[axis] - b[axis])
}

fn dot(a: Point, b: Point) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LENS: Lens = Lens {
        pose: Pose {
            position: [100., 0., 0.],
            axes: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
        },
        projection: 200.,
        radius: 0.,
        focus: 400.,
        near: 1.,
        far: 1000.,
    };

    /// Turned about y, so that the right side goes away from the viewer.
    fn turned(position: [f64; 3], degrees: f64) -> Pose {
        let (sine, cosine) = degrees.to_radians().sin_cos();
        Pose {
            position,
            axes: [[cosine, 0., -sine], [0., 1., 0.], [sine, 0., cosine]],
        }
    }

    fn close(a: [f64; 2], b: [f64; 2]) -> bool {
        (0..2).all(|axis| (a[axis] - b[axis]).abs() < 1e-6)
    }

    #[test]
    fn a_plane_that_faces_the_camera_fills_a_box() {
        let view = LENS.view([-50., -30.], [50., 20.]).unwrap();
        let pose = Pose::at([0., 0., -400.]);
        let seen = view.of(&pose).unwrap().unwrap();
        // Twice as far as where things have their own size, so twice as much.
        let [min, max] = seen.bounds();
        assert!(
            close(min, [0., -60.]) && close(max, [200., 40.]),
            "{seen:?}"
        );
        assert_eq!((seen.nearest, seen.farthest), (400., 400.));
        assert_eq!(LENS.scale(400.), 0.5);
        assert_eq!(view.ahead(&pose, [7., 9.]), 400.);
        for hidden in [-1001., -0.5, 0., 10.] {
            assert_eq!(view.of(&Pose::at([0., 0., hidden])), Ok(None));
        }
        let lost = turned([f64::MAX, 0., f64::MAX], 45.);
        assert_eq!(view.of(&lost), Err(TooFar));
    }

    #[test]
    fn a_turned_plane_is_seen_from_near_to_far() {
        let view = LENS.view([-50., -30.], [50., 20.]).unwrap();
        let pose = turned([100., 0., -300.], 60.);
        let seen = view.of(&pose).unwrap().unwrap();
        assert_eq!(seen.corners.len(), 4);
        for (at, corner) in seen.corners.iter().enumerate() {
            // Each corner lands on a corner of the box.
            let ahead = view.ahead(&pose, *corner);
            let x = corner[0] * pose.axes[0][0] * LENS.scale(ahead);
            let y = corner[1] * LENS.scale(ahead);
            assert!((x.abs() - 50.).abs() < 1e-6, "{x}");
            assert!((y + 30.).abs() < 1e-6 || (y - 20.).abs() < 1e-6, "{y}");
            assert!((seen.nearest - 1e-6..seen.farthest + 1e-6).contains(&ahead));
            // Neighbors follow each other.
            let next = seen.corners[(at + 1) % 4];
            let straight = (0..2).any(|axis| (next[axis] - corner[axis]).abs() < 1e-6);
            let [there, here] = [next, *corner].map(|point| view.ahead(&pose, point));
            assert!(straight || (there - here).abs() > 1.);
        }
        // A plane from the camera to the horizon ends where the lens does.
        let floor = Pose {
            position: [0., 50., 0.],
            axes: [[1., 0., 0.], [0., 0., -1.], [0., -1., 0.]],
        };
        let seen = view.of(&floor).unwrap().unwrap();
        assert!((seen.nearest - 500.).abs() < 1e-6, "{seen:?}");
        assert_eq!(seen.farthest, 1000.);
    }

    #[test]
    fn a_wide_opening_sees_more_of_what_is_out_of_focus() {
        let lens = Lens {
            radius: 10.,
            ..LENS
        };
        let width = |lens: &Lens, ahead: f64| {
            let view = lens.view([-50., -30.], [50., 20.]).unwrap();
            let seen = view.of(&Pose::at([0., 0., -ahead])).unwrap().unwrap();
            let [min, max] = seen.bounds();
            max[0] - min[0]
        };
        // It holds a bit more than that at the focus.
        assert!(width(&lens, 400.) >= width(&LENS, 400.));
        for ahead in [50., 200., 900.] {
            let blur = 2. * 10. * (1. - ahead / 400_f64).abs();
            assert!(width(&lens, ahead) >= width(&LENS, ahead) + blur - 1e-6);
        }
    }
}
