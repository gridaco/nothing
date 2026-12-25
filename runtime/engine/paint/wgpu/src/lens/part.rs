//! How a plane stands before a lens, and how finely each part of it is painted.
use super::{
    album::{self, Spot},
    rays,
};
use crate::{
    average::Quality,
    pixels::{Area, ToPixels},
};
use nothing_picture::{Lens, Pose, Seen};

/// How many pixels an image has for one of the picture, across and down. So a
/// ray that crosses the middle of a pixel can read all four at once, and a
/// plane that faces the camera looks as if it had been painted on the picture
/// itself. On a part of another plane, one is enough: that has as many for each
/// of the picture already.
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
    /// How many pixels an image has for one of those, across and down.
    fineness: f64,
    /// Where the lens is in the plane's units: along its right and its lower
    /// side, and in front of it.
    eye: [f64; 3],
    /// Which way the right and the lower side of the picture and straight ahead
    /// go there.
    axes: [[f64; 3]; 3],
}

/// A part of a plane that has an image of its own.
#[derive(Clone, Debug)]
pub(crate) struct Part {
    /// Counts the planes of the scene.
    pub(crate) plane: usize,
    /// From the plane's units to pixels of the image.
    pub(crate) place: ToPixels,
    /// What rays can meet of it, on the image.
    pub(crate) seen: Area,
    /// They read so far around that.
    pub(crate) margin: f64,
    /// Whether it has fewer pixels than it should, because no image can be so
    /// long.
    pub(crate) is_short: bool,
    /// How many pixels of the image a square of the plane has, with sides of
    /// one unit.
    per_square: f64,
    /// In the middle of the part, how many of them lie behind such a square that
    /// stands one unit ahead.
    behind: f64,
    /// 0 if the pixels of the image lie exactly beneath those of the picture,
    /// and 1 if they don't.
    loose: f64,
    /// How many rays it can take to read all that a pixel shows of it: for the
    /// pixel itself, and for the opening.
    widest: [f64; 2],
    /// For the opening, where it takes the fewest.
    narrowest: f64,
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

    /// How large the square of a pixel is for something so far ahead.
    fn of_pixel(&self, ahead: f64) -> f64 {
        (ahead * self.pixel).powi(2)
    }

    /// The same for the opening.
    fn of_opening(&self, focus: f64, ahead: f64) -> f64 {
        ((1. - ahead / focus) * self.opening).powi(2)
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

impl<'a> Stand<'a> {
    /// `on_part` says that the picture is a part of another plane.
    pub(super) fn new(lens: &'a Lens, onto: ToPixels, pose: &Pose, on_part: bool) -> Self {
        let [right, lower, front] = lens.pose.axes;
        let on_plane = |way: [f64; 3]| pose.axes.map(|axis| dot(way, axis));
        let eye = [0, 1, 2].map(|axis| lens.pose.position[axis] - pose.position[axis]);
        Self {
            lens,
            onto,
            fineness: if on_part { 1. } else { FINENESS },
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

    /// How far ahead a point of the plane is.
    pub(super) fn ahead(&self, at: [f64; 2]) -> f64 {
        self.before(at)[2]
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
        // Through the edge of the opening it can be seen from farther aside.
        let start = start.abs() + self.lens.radius;
        start * self.lens.projection * self.onto.stretch() * (1. / near - 1. / far)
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
    /// what is hardly seen can be short. If something can read more of the plane
    /// there, the image goes on without any change to what it has.
    pub(super) fn part(
        &self,
        plane: usize,
        (seen, all): (&Seen, &Seen),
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
        let place =
            flat.moved([0, 1].map(|axis| self.pixel(at)[axis] * self.fineness - there[axis]));

        let mut area = Area::NOTHING;
        let mut off = 0_f64;
        for &corner in &seen.corners {
            let there = place.at(corner);
            let exact = self.pixel(corner).map(|at| at * self.fineness);
            off = off.max((there[0] - exact[0]).hypot(there[1] - exact[1]));
            area.reach(there);
        }
        let most = if is_rest { SHORT } else { LONGEST };
        let shorter = [0, 1].map(|axis| (most / (area.max[axis] - area.min[axis])).min(1.));
        let place = ToPixels::scaled(shorter).after(&place);
        let mut area = ToPixels::scaled(shorter).area_of(&area);
        for &corner in &all.corners {
            area.reach(place.at(corner));
        }
        let ([a, b, _], [d, e, _]) = (place.across, place.down);
        let per_square = (a * e - b * d).abs();
        let [least, most] = self.starts();
        let known = area.corners().iter().flatten().all(|n| n.is_finite());
        if !(known && per_square.is_finite() && least > 0.) {
            return Part::nothing(plane);
        }
        let middle = (seen.nearest * seen.farthest).sqrt();
        let nearest = seen.nearest.min(all.nearest);
        let farthest = seen.farthest.max(all.farthest);
        let focus = self.lens.focus;
        let blurs = [nearest, farthest].map(|ahead| width.of_opening(focus, ahead));
        let takes = |square| per_square * farthest * square / least;
        let part = Part {
            plane,
            place,
            seen: area,
            margin: 0.,
            is_short: !is_rest && shorter != [1.; 2],
            per_square,
            behind: per_square * middle.powi(3) / ((least + most) / 2.),
            loose: if shorter == [1.; 2] {
                (off * 2.).min(1.)
            } else {
                1.
            },
            widest: [width.of_pixel(farthest), blurs[0].max(blurs[1])].map(takes),
            narrowest: if (nearest..farthest).contains(&focus) {
                0.
            } else {
                per_square * nearest * blurs[0].min(blurs[1]) / most
            },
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
            let along = |side: usize| (x * long[0][side] + y * long[1][side]) * self.fineness;
            [along(0), along(1), 0.]
        });
        ToPixels { across, down }
    }

    /// How far away from the plane rays start, at least and at most, as
    /// `lens.wgsl` counts it.
    fn starts(&self) -> [f64; 2] {
        let [aside, below, _] = self.axes.map(|axis| axis[2]);
        let reach = self.lens.radius * aside.hypot(below);
        let middle = self.eye[2].abs();
        // If it goes through the opening, some start right on it. But none
        // counts as nearer than the points of a disk are to a line through its
        // middle, as the root of their average square.
        [(middle - reach).max(reach / 2.), middle + reach]
    }

    /// How much one divided by how far ahead rays meet the plane changes from
    /// one side of a pixel to the other, wherever they go through the opening.
    /// `aside` is the way of [`Sight`](super::Sight).
    pub(super) fn slope(&self, aside: &ToPixels) -> f64 {
        let [x, y, _] = self.axes.map(|axis| axis[2]);
        let reach = self.lens.radius * x.hypot(y);
        let least = (self.eye[2].abs() - reach).max(0.);
        let [across, down, _] = aside.columns();
        let steep = |[right, lower]: [f64; 2]| (x * right + y * lower).abs();
        (steep(across) + steep(down)) / least
    }

    /// Whether all rays meet both planes at the same distance.
    pub(super) fn is_level_with(&self, other: &Self) -> bool {
        let near = 1e-6;
        let [_, most] = self.starts();
        // Their fronts can point opposite ways.
        [1., -1.].iter().any(|side| {
            let off = |one: f64, other: f64| (one - side * other).abs();
            let mut ways = self.axes.iter().zip(&other.axes);
            ways.all(|(way, other)| off(way[2], other[2]) <= near)
                && off(self.eye[2], other.eye[2]) <= most * near
        })
    }

    /// How far away from the plane the lens is, and with it a ray, for each unit
    /// that it goes across, down and ahead.
    pub(super) fn away(&self) -> [f32; 4] {
        let [across, down, ahead] = self.axes.map(|axis| axis[2] as f32);
        [self.eye[2] as f32, across, down, ahead]
    }

    /// Where the lens is in the units of the plane, and the ways across, down
    /// and ahead, each with another number behind it.
    pub(super) fn numbers(&self, others: [f64; 4]) -> [[f32; 4]; 4] {
        let [across, down, ahead] = self.axes;
        let rows = [self.eye, across, down, ahead];
        std::array::from_fn(|row| {
            let [x, y, away] = rows[row];
            [x, y, away, others[row]].map(|n| n as f32)
        })
    }
}

impl Part {
    /// One that no ray meets.
    pub(super) fn nothing(plane: usize) -> Self {
        Self {
            plane,
            place: ToPixels::scaled([1.; 2]),
            seen: Area::NOTHING,
            margin: 0.,
            is_short: false,
            per_square: 0.,
            behind: 0.,
            loose: 1.,
            widest: [0.; 2],
            narrowest: 0.,
        }
    }

    /// A ray reads what is around the point that it meets, too.
    fn with_margin(self, lens: &Lens) -> Self {
        let halvings = self.halvings(rays::count(lens, Quality::Draft));
        let is_light = lens.radius > 0. && halvings > 0;
        let spread = if is_light { album::REACH } else { 0. };
        let margin = 1. + 1.5 * f64::from(1_u32 << halvings) + spread;
        Self {
            seen: self.seen.wider(margin),
            margin,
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
            margin: 0.,
            is_short: self.is_short,
            per_square: self.per_square * part,
            behind: self.behind * part,
            loose: self.loose,
            widest: [pixel, opening * part],
            narrowest: self.narrowest * part,
        };
        part.with_margin(lens)
    }

    /// How many pixels of its image lie beneath one of the picture, in the middle
    /// of the part.
    pub(super) fn beneath(&self, width: &Width) -> f64 {
        self.behind * width.of_pixel(1.) * READ
    }

    /// How often its image has to be halved, so that each of so many rays can
    /// read as much of it as the ray stands for.
    pub(super) fn halvings(&self, rays: u32) -> u32 {
        let widest: f64 = self.widest.iter().sum();
        let times = (widest / f64::from(rays)).log2() / 2.;
        times.ceil().clamp(0., HALVINGS) as u32
    }

    /// How often its image can be halved, and each of so many rays still reads
    /// at least one of its pixels wherever it meets the part.
    pub(super) fn hides(&self, rays: u32) -> u32 {
        // Numbers that are rounded have to stay below.
        let times = (self.narrowest / f64::from(rays)).log2() / 2. - 1e-4;
        times.floor().clamp(0., HALVINGS) as u32
    }

    /// What `lens.wgsl` reads about it, and about its spot on the album. An open
    /// lens has to know whether the image itself is there, any other one how its
    /// pixels lie.
    pub(super) fn numbers(&self, spot: Option<&Spot>, is_light: bool) -> [[f32; 4]; 3] {
        let Some(Spot {
            block,
            by,
            is_hidden,
        }) = spot
        else {
            // No point lies in such a box.
            return [[0., 0., 0., 1.]; 3];
        };
        let last = if is_light {
            f64::from(!is_hidden)
        } else {
            self.loose
        };
        let place = self.place.moved(by.map(f64::from));
        let Area { min, max } = block.area();
        let ([a, b, c], [d, e, f]) = (place.across, place.down);
        [
            [a, b, c, min[0]],
            [d, e, f, min[1]],
            [max[0], max[1], self.per_square, last],
        ]
        .map(|row| row.map(|n| n as f32))
    }
}
