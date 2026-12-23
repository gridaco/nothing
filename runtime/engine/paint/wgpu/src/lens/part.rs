//! How a plane stands before a lens, and how finely each part of it is painted.
use super::rays;
use crate::{
    average::Quality,
    pixels::{Area, Block, ToPixels},
};
use nothing_picture::{Lens, Pose, Seen};

/// How many pixels an image has for one of the picture, across and down. So a
/// ray that crosses the middle of a pixel can read all four at once, and a
/// plane that faces the camera looks as if it had been painted on the picture
/// itself.
const FINENESS: f64 = 2.;

/// How many pixels of the image a ray takes in when it reads between them.
const READ: f64 = 3.;

/// How often an image can be halved. The rays of a lens that blurs even more
/// leave gaps.
const HALVINGS: f64 = 8.;

/// How much of its share of a blur a pixel covers that a ray reads. It reads
/// between pixels, so neighbors still overlap, and a point far out of focus
/// becomes a disk without spots.
pub(super) const SHARE: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// The longest side of an image, and of one that takes less than a pixel of
/// the picture.
const LONGEST: f64 = 8000.;
const SHORT: f64 = 512.;

/// A plane as a lens sees it.
#[derive(Clone, Debug)]
pub(super) struct Stand<'a> {
    lens: &'a Lens,
    /// From the units of the scene to pixels of the picture, counted from the
    /// middle.
    onto: ToPixels,
    /// Where the lens is in the plane's units: along its right and its lower
    /// side, and in front of it.
    eye: [f64; 3],
    /// Which way the right and the lower side of the picture and straight ahead
    /// go there.
    axes: [[f64; 3]; 3],
}

/// A part of a plane that has an image of its own.
#[derive(Debug)]
pub(crate) struct Part {
    /// Counts the planes of the scene.
    pub(crate) plane: usize,
    /// From the plane's units to pixels of the image.
    pub(crate) place: ToPixels,
    /// What rays can meet of it, on the image.
    pub(crate) seen: Area,
    /// How many pixels of the image a square takes, one unit ahead of the lens
    /// and with sides of one unit. For other distances it is times as many.
    strength: f64,
    /// 0 if the pixels of the image lie exactly beneath those of the picture,
    /// and 1 if they don't.
    loose: f64,
    /// How many rays it can take to read all that a pixel shows of it: for the
    /// pixel itself, and for the opening.
    widest: [f64; 2],
}

/// How wide something is that a pixel shows of a plane right in front of the
/// lens. A square with these sides, in pixels of the image, tells how many rays
/// it takes to read all of it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Width {
    /// The pixel itself, one unit ahead.
    pub(super) pixel: f64,
    /// All that the opening can show of a point next to it.
    pub(super) opening: f64,
}

impl Width {
    /// `pixel` is as wide as a pixel is one unit ahead.
    pub(super) fn new(lens: &Lens, pixel: f64) -> Self {
        let room = std::f64::consts::PI * SHARE;
        Self {
            pixel: pixel / READ.sqrt(),
            opening: lens.radius * room.sqrt(),
        }
    }

    /// On a picture that is halved so often.
    pub(super) fn halved(&self, [across, down]: [u32; 2]) -> Self {
        Self {
            pixel: self.pixel * 2_f64.powi((across + down) as i32).sqrt(),
            ..*self
        }
    }

    /// How large each of the squares is, at most.
    fn most(&self, focus: f64, [nearest, farthest]: [f64; 2]) -> [f64; 2] {
        let blur = [nearest, farthest].map(|ahead| (1. - ahead / focus).abs());
        let sides = [farthest * self.pixel, blur[0].max(blur[1]) * self.opening];
        sides.map(|side| side.powi(2))
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

impl<'a> Stand<'a> {
    pub(super) fn new(lens: &'a Lens, onto: ToPixels, pose: &Pose) -> Self {
        let [right, lower, front] = lens.pose.axes;
        let on_plane = |way: [f64; 3]| pose.axes.map(|axis| dot(way, axis));
        let eye = [0, 1, 2].map(|axis| lens.pose.position[axis] - pose.position[axis]);
        Self {
            lens,
            onto,
            eye: on_plane(eye),
            axes: [right, lower, front.map(|n| -n)].map(on_plane),
        }
    }

    /// Where a point of the plane stands before the lens: to the right, down,
    /// and ahead.
    fn before(&self, [x, y]: [f64; 2]) -> [f64; 3] {
        let way = [x - self.eye[0], y - self.eye[1], -self.eye[2]];
        self.axes.map(|axis| dot(way, axis))
    }

    /// The point of the picture that shows it through the middle of the lens.
    fn pixel(&self, at: [f64; 2]) -> [f64; 2] {
        let [right, down, ahead] = self.before(at);
        let scale = self.lens.projection / ahead;
        self.onto.at([right * scale, down * scale])
    }

    /// How far that point moves with each unit to the plane's right, and with
    /// each to its lower side.
    fn moves(&self, at: [f64; 2]) -> [[f64; 2]; 2] {
        let [right, down, ahead] = self.before(at);
        let scale = self.lens.projection / ahead;
        let ([a, b, _], [d, e, _]) = (self.onto.across, self.onto.down);
        [0, 1].map(|side| {
            let [x, y, farther] = self.axes.map(|axis| axis[side]);
            let x = (x - farther * right / ahead) * scale;
            let y = (y - farther * down / ahead) * scale;
            [a * x + b * y, d * x + e * y]
        })
    }

    /// How far apart in the picture two distances are on the plane, in pixels.
    pub(super) fn rises(&self, near: f64, far: f64) -> f64 {
        // A step on the plane that stays at the same distance goes aside, and
        // the picture rises across from it.
        let [slope, level] = self.ways();
        let [x, y, _] = self
            .axes
            .map(|axis| axis[0] * level[0] + axis[1] * level[1]);
        let across = |[right, down, _]: [f64; 3]| down * x - right * y;
        let [zero, one] = [[0.; 2], slope].map(|at| self.before(at));
        let steep = one[2] - zero[2];
        if steep == 0. {
            return 0.;
        }
        let start = across(zero) - zero[2] * (across(one) - across(zero)) / steep;
        (start * self.lens.projection * self.onto.stretch() * (1. / near - 1. / far)).abs()
    }

    /// Two ways on the plane: the one that goes away fastest, and the one that
    /// stays at the same distance.
    fn ways(&self) -> [[f64; 2]; 2] {
        let [x, y, _] = self.axes[2];
        let steep = x.hypot(y);
        if steep < 1e-9 {
            [[1., 0.], [0., 1.]]
        } else {
            [[x / steep, y / steep], [-y / steep, x / steep]]
        }
    }

    /// The part of the plane that is seen from some distance on. An image of
    /// what is hardly seen can be short.
    pub(super) fn part(
        &self,
        plane: usize,
        seen: &Seen,
        near: f64,
        is_rest: bool,
        width: Width,
    ) -> Part {
        let [slope, level] = self.ways();
        let range = |way: [f64; 2]| {
            let along = (seen.corners.iter()).map(|at| at[0] * way[0] + at[1] * way[1]);
            along.fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], n| {
                [low.min(n), high.max(n)]
            })
        };
        // The image is right for the nearest point in the middle.
        let [low, high] = range(slope);
        let zero = self.before([0.; 2])[2];
        let steep = self.axes[2][0].hypot(self.axes[2][1]);
        let down = if steep < 1e-9 {
            (low + high) / 2.
        } else {
            ((near - zero) / steep).clamp(low, high)
        };
        let aside = range(level).iter().sum::<f64>() / 2.;
        let at = [0, 1].map(|axis| slope[axis] * down + level[axis] * aside);
        let flat = self.image(at);
        let there = flat.at(at);
        let place = flat.moved([0, 1].map(|axis| self.pixel(at)[axis] * FINENESS - there[axis]));

        let mut area = Area::NOTHING;
        let mut off = 0_f64;
        for &corner in &seen.corners {
            let there = place.at(corner);
            let exact = self.pixel(corner).map(|at| at * FINENESS);
            off = off.max((there[0] - exact[0]).hypot(there[1] - exact[1]));
            area.reach(there);
        }
        let most = if is_rest { SHORT } else { LONGEST };
        let shorter = [0, 1].map(|axis| (most / (area.max[axis] - area.min[axis])).min(1.));
        let place = ToPixels::scaled(shorter).after(&place);
        let area = ToPixels::scaled(shorter).area_of(&area);
        let ([a, b, _], [d, e, _]) = (place.across, place.down);
        let strength = ((a * e - b * d) / self.eye[2]).abs();
        let known = area.corners().iter().flatten().all(|n| n.is_finite());
        if !(known && strength.is_finite()) {
            return Part::nothing(plane);
        }
        let widest = width.most(self.lens.focus, [seen.nearest, seen.farthest]);
        let part = Part {
            plane,
            place,
            seen: area,
            strength,
            loose: if shorter == [1.; 2] {
                (off * 2.).min(1.)
            } else {
                1.
            },
            widest: widest.map(|widest| strength * seen.farthest * widest),
        };
        part.with_margin(self.lens)
    }

    /// The way from the plane to an image that shows it like the picture does
    /// around one point, only finer.
    fn image(&self, at: [f64; 2]) -> ToPixels {
        let [[a, d], [b, e]] = self.moves(at);
        // Through the edge of a wide lens a plane can be seen from farther
        // aside, and shows more of its depth.
        let ahead = self.before(at)[2];
        let wide = self.lens.radius * self.lens.projection / (ahead * ahead);
        let [x, y, _] = self.axes[2].map(|slope| slope * wide * self.onto.stretch());
        // How long units are in the picture, without how they are turned.
        let (xx, xy, yy) = (
            a * a + d * d + x * x,
            a * b + d * e + x * y,
            b * b + e * e + y * y,
        );
        let area = (xx * yy - xy * xy).max(0.).sqrt();
        let whole = (xx + yy + 2. * area).sqrt();
        let long = [[xx + area, xy], [xy, yy + area]].map(|row| row.map(|n| n / whole));
        // And that turn. A plane can be seen from behind, too.
        let turn = if a * e - b * d < 0. {
            let (sine, cosine) = (b + d).atan2(a - e).sin_cos();
            [[cosine, sine], [sine, -cosine]]
        } else {
            let (sine, cosine) = (d - b).atan2(a + e).sin_cos();
            [[cosine, -sine], [sine, cosine]]
        };
        let [across, down] = turn.map(|[x, y]| {
            let along = |side: usize| (x * long[0][side] + y * long[1][side]) * FINENESS;
            [along(0), along(1), 0.]
        });
        ToPixels { across, down }
    }

    /// What `lens.wgsl` reads about the plane.
    pub(super) fn numbers(&self, nearest: f64, first: usize, last: usize) -> [[f32; 4]; 4] {
        let [across, down, ahead] = self.axes;
        [
            (self.eye, nearest),
            (across, first as f64),
            (down, last as f64),
            (ahead, 0.),
        ]
        .map(|([x, y, away], other)| [x, y, away, other].map(|n| n as f32))
    }
}

impl Part {
    /// One that no ray meets.
    pub(super) fn nothing(plane: usize) -> Self {
        Self {
            plane,
            place: ToPixels::scaled([1.; 2]),
            seen: Area::NOTHING,
            strength: 0.,
            loose: 1.,
            widest: [0.; 2],
        }
    }

    /// A ray reads what is around the point that it meets, too.
    fn with_margin(self, lens: &Lens) -> Self {
        let fewest = rays::count(lens, Quality::Draft);
        let margin = 1. + 1.5 * f64::from(1_u32 << self.halvings(fewest));
        Self {
            seen: self.seen.wider(margin),
            ..self
        }
    }

    /// The same for a picture that is halved so often. Its pixels grow with
    /// those of the image, but the opening of the lens stays.
    pub(super) fn halved(&self, times: [u32; 2], lens: &Lens) -> Self {
        let small = ToPixels::halving(times);
        let part = 0.5_f64.powi((times[0] + times[1]) as i32);
        let [pixel, opening] = self.widest;
        let part = Self {
            plane: self.plane,
            place: small.after(&self.place),
            seen: small.area_of(&self.seen),
            strength: self.strength * part,
            loose: self.loose,
            widest: [pixel, opening * part],
        };
        part.with_margin(lens)
    }

    /// How often its image has to be halved, so that each of so many rays can
    /// read as much of it as the ray stands for.
    pub(super) fn halvings(&self, rays: u32) -> u32 {
        let widest: f64 = self.widest.iter().sum();
        let times = (widest / f64::from(rays)).log2() / 2.;
        times.ceil().clamp(0., HALVINGS) as u32
    }

    /// What `lens.wgsl` reads about it. It lies on the first block of the
    /// album, and the second one is the same on its own image.
    pub(super) fn numbers(&self, on: Option<(Block, Block)>) -> [[f32; 4]; 3] {
        let Some((spot, block)) = on else {
            // No point lies in such a box.
            return [[0., 0., 0., 1.], [0., 0., 0., 1.], [0.; 4]];
        };
        let by = [0, 1].map(|axis| f64::from(spot.min[axis] - block.min[axis]));
        let place = self.place.moved(by);
        let Area { min, max } = spot.area();
        let ([a, b, c], [d, e, f]) = (place.across, place.down);
        [
            [a, b, c, min[0]],
            [d, e, f, min[1]],
            [max[0], max[1], self.strength, self.loose],
        ]
        .map(|row| row.map(|n| n as f32))
    }
}
