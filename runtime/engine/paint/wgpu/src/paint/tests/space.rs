//! Planes in space, against a tracer that follows very many rays one by one.
use super::*;
use crate::{
    cut::rough,
    pixels::{Area, Block, ToPixels},
};
use nothing_picture::{Behind, Item, Lens, Plane, Pose, Space};

pub(super) const SIZE: [u32; 2] = [96, 64];

/// A scene with planes, turned and scaled around the middle of a picture.
pub(super) struct View {
    pub(super) size: [u32; 2],
    pub(super) lens: Lens,
    pub(super) planes: Vec<(Pose, Items)>,
    pub(super) background: Option<Color>,
    pub(super) extent: [f64; 2],
    /// In degrees.
    pub(super) turn: f64,
    pub(super) scale: f64,
}

/// All that a view shows, in front of a blue wall.
pub(super) fn view(lens: Lens, planes: Vec<(Pose, Items)>) -> View {
    View {
        size: SIZE,
        lens,
        planes,
        background: Some(color(0.1, 0.15, 0.3, 1.)),
        extent: SIZE.map(f64::from),
        turn: 0.,
        scale: 1.,
    }
}

/// A camera in front of the middle. What is 200 away has its own size.
pub(super) fn lens() -> Lens {
    Lens {
        pose: Pose::at([48., 32., 200.]),
        projection: 200.,
        radius: 0.,
        focus: 200.,
        near: 1.,
        far: 10_000.,
    }
}

pub(super) fn open(radius: f64) -> Lens {
    Lens { radius, ..lens() }
}

/// Turned about its lower side by the first angle, then about its right side by
/// the other one, in degrees.
pub(super) fn turned(position: [f64; 3], about_down: f64, about_right: f64) -> Pose {
    let (a, b) = about_down.to_radians().sin_cos();
    let (c, d) = about_right.to_radians().sin_cos();
    Pose {
        position,
        axes: [[b, 0., -a], [a * c, d, b * c], [a * d, -c, b * d]],
    }
}

/// The same plane, moved so that a point of it lies where its zero point was.
fn around(point: [f64; 2], pose: Pose) -> Pose {
    let [across, down, _] = pose.axes;
    let there = |axis: usize| across[axis] * point[0] + down[axis] * point[1];
    Pose {
        position: [0, 1, 2].map(|axis| pose.position[axis] - there(axis)),
        ..pose
    }
}

/// A board of 60 x 40 units with colored squares, one of them see-through, and
/// a white dot.
fn board(paint: Color) -> Items {
    let mut items = Items::default();
    let mut add = |shape, paint| items.push(Place::HERE, drawing(shape, plain(paint)));
    add(rect([0.3, 0.3], [59.7, 39.7]), paint);
    add(rect([4., 6.], [16.6, 18.]), color(1., 0.9, 0.2, 1.));
    add(rect([22., 6.4], [34., 18.]), color(0.9, 0.2, 0.1, 1.));
    add(rect([40.3, 6.], [52., 18.2]), color(0.1, 0.8, 0.7, 0.5));
    add(dot([30., 30.], 8.), color(1., 1., 1., 1.));
    items
}

pub(super) fn dark() -> Items {
    board(color(0.2, 0.1, 0.2, 1.))
}

fn dot(at: [f32; 2], radius: f32) -> Shared<Outline> {
    Shared::new(Outline::Ellipse(Bounds {
        min: at.map(|at| at - radius),
        max: at.map(|at| at + radius),
    }))
}

/// What stands on a plane, from the lowest up, with a box around each thing. Most
/// rays miss most of them, and don't have to look then.
struct Flat(Vec<(Area, Picture)>);

impl Flat {
    fn of(items: &Items) -> Self {
        let flat = |items| Picture::of([800; 2], items);
        let alone = |item: &Item| {
            let Kind::Drawing(Drawing { shape, inks }) = &item.kind else {
                return None;
            };
            let Shape::Outline(outline) = shape else {
                return None;
            };
            let place = ToPixels::scaled([1.; 2]).stand(&item.place);
            let mut one = Items::default();
            one.push(item.place, item.kind.clone());
            (inks.iter().all(|ink| ink.blend == Blend::Normal))
                .then(|| (place.area(&rough(outline)), flat(one)))
        };
        let things: Option<_> = items.iter().map(|thing| alone(thing.item)).collect();
        Self(things.unwrap_or_else(|| vec![(Area::EVERYWHERE, flat(items.clone()))]))
    }

    fn at(&self, at: [f64; 2]) -> Shade {
        let near = self.0.iter().filter(|(Area { min, max }, _)| {
            (0..2).all(|axis| min[axis] <= at[axis] && at[axis] <= max[axis])
        });
        near.fold([0.; 4], |below, (_, thing)| lay(thing.at(at), below))
    }
}

/// Lay a color over another one.
fn lay(shade: Shade, below: Shade) -> Shade {
    [0, 1, 2, 3].map(|part| shade[part] + below[part] * (1. - shade[3]))
}

impl View {
    fn space(&self) -> Space {
        let planes = self.planes.iter().map(|(pose, items)| Plane {
            pose: *pose,
            items: items.clone(),
        });
        Space {
            lens: self.lens,
            planes: planes.collect(),
        }
    }

    pub(super) fn picture(&self) -> Picture {
        let scene = Scene {
            extent: self.extent,
            background: self.background,
            effects: Vec::new(),
            content: Content::Space(self.space()),
        };
        let mut picture = Picture::of(self.size, Items::default());
        if self.turn == 0. && self.scale == 1. {
            picture.scene = scene;
            return picture;
        }
        let (sine, cosine) = self.turn.to_radians().sin_cos();
        let [a, b] = [cosine, sine].map(|part| part * self.scale);
        let [x, y] = self.extent.map(|side| side / 2.);
        let [across, down] = self.middle();
        let place = Place {
            across: [a, -b, across - a * x + b * y].map(|part| part as f32),
            down: [b, a, down - b * x - a * y].map(|part| part as f32),
        };
        let mut items = Items::default();
        items.push(place, Kind::Scene(Shared::new(scene)));
        Picture::of(self.size, items)
    }

    fn middle(&self) -> [f64; 2] {
        self.size.map(|side| f64::from(side) / 2.)
    }

    /// What a ray shows that crosses the picture at one point, and the opening
    /// of the lens at another.
    fn ray(&self, flat: &[Flat], at: [f64; 2], through: [f64; 2]) -> Shade {
        let dot = |a: [f64; 3], b: [f64; 3]| (0..3).map(|axis| a[axis] * b[axis]).sum::<f64>();
        let (sine, cosine) = self.turn.to_radians().sin_cos();
        let middle = self.middle();
        let [x, y] = [0, 1].map(|axis| (at[axis] - middle[axis]) / self.scale);
        let aside = [x * cosine + y * sine, y * cosine - x * sine];
        if (0..2).any(|axis| aside[axis].abs() > self.extent[axis] / 2.) {
            return [0.; 4];
        }
        let lens = &self.lens;
        let [right, lower, front] = lens.pose.axes;
        let bend = [0, 1].map(|side| aside[side] / lens.projection - through[side] / lens.focus);
        let start = |axis: usize| {
            lens.pose.position[axis] + right[axis] * through[0] + lower[axis] * through[1]
        };
        let way = |axis: usize| right[axis] * bend[0] + lower[axis] * bend[1] - front[axis];
        let (start, way) = ([0, 1, 2].map(start), [0, 1, 2].map(way));
        let mut met = Vec::new();
        for (number, ((pose, _), flat)) in self.planes.iter().zip(flat).enumerate() {
            let to_plane = [0, 1, 2].map(|axis| pose.position[axis] - start[axis]);
            let ahead = dot(to_plane, pose.axes[2]) / dot(way, pose.axes[2]);
            if (lens.near..=lens.far).contains(&ahead) {
                let from = [0, 1, 2].map(|axis| way[axis] * ahead - to_plane[axis]);
                let at = [dot(from, pose.axes[0]), dot(from, pose.axes[1])];
                met.push((ahead, number, flat.at(at)));
            }
        }
        // The farthest first. Of two at the same distance the later one covers.
        met.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let ground = self.background.map_or([0.; 4], |color| {
            let alpha = f64::from(color.alpha);
            let [red, green, blue] = [color.red, color.green, color.blue].map(f64::from);
            [red * alpha, green * alpha, blue * alpha, alpha]
        });
        (met.iter()).fold(ground, |below, (_, _, shade)| lay(*shade, below))
    }

    /// The average of very many rays. Those that pass the opening at one point
    /// show a pixel as if the lens were closed, so all points of the pixel mix as
    /// they are stored. Then all points of the opening are averaged as light.
    fn traced(&self, flat: &[Flat], pixel: [u32; 2]) -> Shade {
        let (rays, many) = if self.lens.radius > 0. {
            (400, 6)
        } else {
            (1, 10)
        };
        let mut all = [0.; 4];
        for ray in 0..rays {
            let away = self.lens.radius * ((f64::from(ray) + 0.5) / f64::from(rays)).sqrt();
            // Turned a little for every pixel, and moved a little for every ray,
            // so that they don't stand in rows.
            let angle = f64::from(ray) * 2.399963 + f64::from(pixel[0] * 7 + pixel[1] * 13);
            let through = [away * angle.cos(), away * angle.sin()];
            let moved = [0.754878, 0.569840].map(|step| (0.5 + f64::from(ray) * step).fract());
            // Look at so many points across and down.
            let points = |count: u32| {
                (0..count * count).map(move |number| {
                    let at = [number % count, number / count];
                    let at = [0, 1].map(|axis| {
                        let part = (f64::from(at[axis]) + moved[axis]) / f64::from(count);
                        f64::from(pixel[axis]) + part
                    });
                    self.ray(flat, at, through)
                })
            };
            // Only edges need many.
            let few: Vec<_> = points(4).collect();
            let sum = if few.iter().all(|shade| *shade == few[0]) {
                few[0]
            } else {
                let mut sum = [0.; 4];
                points(many).for_each(|shade| add(&mut sum, shade, f64::from(many * many)));
                sum
            };
            add(&mut all, change(sum, light), f64::from(rays));
        }
        change(all, stored)
    }

    /// The same for some pixels at once.
    fn traced_all(&self, pixels: &[usize]) -> Vec<Shade> {
        let flat: Vec<_> = (self.planes.iter())
            .map(|(_, items)| Flat::of(items))
            .collect();
        let traced = |&at: &usize| {
            let [width, _] = self.size;
            self.traced(&flat, [at as u32 % width, at as u32 / width])
        };
        std::thread::scope(|scope| {
            let parts = pixels.chunks(pixels.len().div_ceil(8));
            let parts: Vec<_> = parts
                .map(|part| scope.spawn(move || part.iter().map(traced).collect::<Vec<_>>()))
                .collect();
            (parts.into_iter())
                .flat_map(|part| part.join().unwrap())
                .collect()
        })
    }

    /// How far a painted picture is from the traced one, at most and on
    /// average, in 255ths. Looks at every so many pixels.
    fn off(&self, painter: &mut Painter, quality: Quality, every: usize) -> [f64; 2] {
        self.off_from(&paint(painter, &self.picture(), quality), every)
    }

    /// The same for one that is painted already.
    fn off_from(&self, painted: &[[u8; 4]], every: usize) -> [f64; 2] {
        let pixels: Vec<_> = (0..painted.len()).step_by(every).collect();
        let traced = self.traced_all(&pixels);
        let off = pixels.iter().zip(traced).map(|(&at, shade)| {
            let parts = painted[at].iter().zip(shade);
            let parts = parts.map(|(&byte, part)| (f64::from(byte) - part * 255.).abs());
            parts.fold(0., f64::max)
        });
        let off: Vec<_> = off.collect();
        let mean = off.iter().sum::<f64>() / off.len() as f64;
        [off.into_iter().fold(0., f64::max), mean]
    }
}

fn add(sum: &mut Shade, shade: Shade, count: f64) {
    for (sum, part) in sum.iter_mut().zip(shade) {
        *sum += part / count;
    }
}

pub(super) fn crossing() -> Vec<(Pose, Items)> {
    vec![
        (turned([18., 12., 20.], 40., 0.), dark()),
        (
            turned([18., 12., -20.], -40., 0.),
            board(color(0.2, 0.5, 0.2, 1.)),
        ),
    ]
}

#[test]
fn planes_show_what_rays_meet() {
    let one = |pose| vec![(pose, dark())];
    // This one goes from 200 to 239 ahead.
    let away = || one(turned([18.2, 12.3, 0.], 40., 0.));
    let short = |lens| Lens {
        near: 207.,
        far: 230.,
        ..lens
    };
    let views = [
        ("facing", view(lens(), one(Pose::at([18.3, 12.6, 33.])))),
        (
            "turned",
            view(lens(), one(turned([18.2, 12.3, 0.], 40., 0.))),
        ),
        (
            "both ways",
            view(lens(), one(turned([18., 12., 30.], -50., 30.))),
        ),
        (
            "nearly from its edge",
            view(lens(), one(turned([20., 12., 0.], 0., 80.))),
        ),
        (
            "from behind",
            view(lens(), one(turned([78., 12., 0.], 160., 10.))),
        ),
        ("two that cross", view(lens(), crossing())),
        (
            "without a wall",
            View {
                background: None,
                ..view(lens(), crossing())
            },
        ),
        (
            "in a turned scene",
            View {
                extent: [70., 50.],
                turn: 25.,
                scale: 1.3,
                ..view(lens(), crossing())
            },
        ),
        ("near", view(open(8.), one(Pose::at([18., 12., 80.])))),
        (
            "partly in focus",
            view(open(8.), one(turned([18.2, 12.3, 0.], 50., 0.))),
        ),
        ("two that cross, blurred", view(open(8.), crossing())),
        ("cut at both ends of the lens", view(short(lens()), away())),
        ("cut there and blurred", view(short(open(8.)), away())),
        (
            "a wide lens, without a wall",
            View {
                background: None,
                ..view(open(40.), one(turned([18., 12., 0.], 50., 20.)))
            },
        ),
    ];
    let mut painter = painter();
    for (name, view) in views {
        let every = if view.lens.radius > 0. { 13 } else { 3 };
        let [most, mean] = view.off(&mut painter, Quality::Finished, every);
        // Tilted edges can be a little softer.
        assert!(most < 25. && mean < 1.5, "{name}: {most:.1} {mean:.2}");
    }
}

/// Which of two planes that cross is in front changes along a line. It has to
/// be the right one while the camera moves past them.
#[test]
fn planes_cross_where_they_should_while_the_camera_moves() {
    let mut painter = painter();
    for step in 0..6 {
        let part = f64::from(step) / 5.;
        let camera = turned(
            [48. - 70. * part, 32. + 9. * part, 200. - 60. * part],
            -24. * part,
            0.,
        );
        for radius in [0., 5.] {
            let lens = Lens {
                pose: camera,
                ..open(radius)
            };
            let view = view(lens, crossing());
            let painted = paint(&mut painter, &view.picture(), Quality::Finished);
            // At least a third of the picture shows them.
            let wall = painted.iter().filter(|pixel| **pixel == painted[0]);
            assert!(wall.count() * 3 < painted.len() * 2);
            let every = if radius > 0. { 13 } else { 3 };
            let [most, mean] = view.off_from(&painted, every);
            assert!(
                most < 25. && mean < 1.5,
                "{step} {radius}: {most:.1} {mean:.2}"
            );
        }
    }
}

/// Seen exactly from its edge, a card is a line without width. But an open lens
/// sees a little of both its sides, so a card that flips never blinks.
#[test]
fn a_card_is_seen_from_its_edge_through_an_open_lens() {
    // Similar tones, so that it makes no difference how they are averaged.
    let gray = |byte: u8| {
        let part = f32::from(byte) / 255.;
        color(part, part, part, 1.)
    };
    let card = |sides: [f32; 2], inset, byte| {
        let mut items = Items::default();
        let shape = rect([inset; 2], sides.map(|side| side - inset));
        items.push(Place::HERE, drawing(shape, plain(gray(byte))));
        items
    };
    let size = [32; 2];
    let mut painter = painter();
    for radius in [2., 20.] {
        let lens = Lens {
            pose: Pose::at([16., 16., 200.]),
            ..open(radius)
        };
        for (step, beside) in [0.3, 1.7, 0.].into_iter().cycle().take(17).enumerate() {
            // From 170 to 230 ahead.
            let degrees = 88.4 + step as f64 / 5.;
            for (pose, sides) in [
                (turned([16. + beside, 4., 30.], degrees, 0.), [60., 24.]),
                (turned([4., 16. + beside, -30.], 0., degrees), [24., 60.]),
            ] {
                // Another one lies on top of a dark one.
                let planes = vec![(pose, card(sides, 8., 60)), (pose, card(sides, 0., 140))];
                let view = View {
                    size,
                    extent: size.map(f64::from),
                    background: Some(gray(100)),
                    ..view(lens, planes)
                };
                let [most, _] = view.off(&mut painter, Quality::Finished, 7);
                assert!(most < 8., "{radius} {degrees} {beside}: {most:.1}");
            }
        }
    }
}

/// A floor that passes through the opening is seen from both sides, and some rays
/// start right on it. Those don't stand for more of it than others, or they'd
/// take in what is beside it.
#[test]
fn a_floor_through_an_open_lens_keeps_its_light() {
    let mut items = Items::default();
    let floor = rect([10., 10.], [790., 790.]);
    items.push(Place::HERE, drawing(floor, plain(color(0.9, 0.9, 0.9, 1.))));
    let mut painter = painter();
    for (radius, below) in [(9., 5.), (18., 1.)] {
        // From 20 behind the lens to 760 ahead.
        let pose = turned([-352., 32. + below, -580.], 0., 90.);
        let view = View {
            background: Some(color(0.1, 0.1, 0.1, 1.)),
            ..view(open(radius), vec![(pose, items.clone())])
        };
        let [most, mean] = view.off(&mut painter, Quality::Finished, 13);
        assert!(most < 9. && mean < 2.6, "{radius}: {most:.1} {mean:.2}");
    }
}

/// A plane that leans is painted in parts, and of those that are far out of focus
/// there are only copies. If a ray looked for more than that, something solid
/// would get holes where such a part ends.
#[test]
fn solid_things_stay_solid_on_planes_that_lean() {
    let [ground, ink] = [color(1., 1., 1., 1.), color(0.6, 0.2, 0.8, 1.)];
    let size = [72, 48];
    let mut painter = painter();
    let turns = [
        (68., 60.),
        (-52., 52.),
        (0., 70.),
        (65., -38.),
        (45., 0.),
        (30., 80.),
    ];
    for (across, down) in turns {
        for number in 0..8_u32 {
            let some =
                |bit: u32, one: f64, other: f64| if number >> bit & 1 == 0 { one } else { other };
            let radius = some(0, 2., 8.);
            let lens = Lens {
                pose: Pose::at([36., 24., 200.]),
                focus: some(1, 200., 420.),
                ..open(radius)
            };
            let middle = turned([36., 24., some(2, 0., 60.)], across, down);
            // A square that reaches so far to all sides.
            let square = |half: f32| {
                let shape = rect([300. - half; 2], [300. + half; 2]);
                let mut items = Items::default();
                items.push(Place::HERE, drawing(shape, plain(ink)));
                View {
                    size,
                    extent: size.map(f64::from),
                    background: Some(ground),
                    ..view(lens, vec![(around([300.; 2], middle), items)])
                }
            };
            // Which pixels show a smaller one from all their corners and through
            // the whole opening.
            let smaller = square(150.);
            let flat = [Flat::of(&smaller.planes[0].1)];
            let is_inside = |pixel: &usize| {
                let [x, y] = [pixel % 72, pixel / 72].map(|at| at as f64);
                (0..32).all(|ray| {
                    let corner = [x + f64::from(ray % 2), y + f64::from(ray / 2 % 2)];
                    let turn = f64::from(ray / 4) * std::f64::consts::FRAC_PI_4;
                    let through = [turn.cos(), turn.sin()].map(|part| part * radius * 1.09);
                    smaller.ray(&flat, corner, through)[1] < 0.5
                })
            };
            let inside: Vec<_> = (0..72 * 48).filter(is_inside).collect();
            assert!(
                inside.len() > 500,
                "{across} {down} {number}: {}",
                inside.len()
            );
            let picture = square(250.).picture();
            for quality in [Quality::Draft, Quality::Finished] {
                let painted = paint(&mut painter, &picture, quality);
                let is_hole = |at: &&usize| painted[**at] != [153, 51, 204, 255];
                let holes = inside.iter().filter(is_hole).count();
                assert!(holes == 0, "{across} {down} {number} {quality:?}: {holes}");
            }
        }
    }
}

/// In focus all rays of a point meet the same spot. So however wide the lens is
/// open, thin lines are as bold there as without an opening.
#[test]
fn what_is_in_focus_is_as_bold_as_through_a_closed_lens() {
    let [black, white] = [0., 1.].map(|shade| color(shade, shade, shade, 1.));
    let mut painter = painter();
    for (ground, ink) in [(black, white), (white, black)] {
        let mut lines = Items::default();
        for line in 0..18 {
            let at = line as f32 * 3.3;
            let line = rect([at, 0.], [at + 0.6, 40.]);
            lines.push(Place::HERE, drawing(line, plain(ink)));
        }
        let mut painted = |lens, pose| {
            let view = View {
                background: Some(ground),
                ..view(lens, vec![(pose, lines.clone())])
            };
            let bytes = paint(&mut painter, &view.picture(), Quality::Finished);
            bytes.into_iter().map(|[red, ..]| red).collect::<Vec<_>>()
        };
        let facing = Pose::at([18.3, 12.6, 0.]);
        let closed = painted(lens(), facing);
        for radius in [0.5, 20., 2500., 250_000.] {
            let open = painted(open(radius), facing);
            let off = closed.iter().zip(&open).map(|(a, b)| a.abs_diff(*b));
            assert!(off.clone().max() <= Some(2), "{radius}: {:?}", off.max());
        }

        // All of a plane that leans is in focus only if the lens is hardly open.
        for (across, down) in [(50., 20.), (10., 20.), (70., 0.), (0., 60.)] {
            let leaning = turned([18., 12., 0.], across, down);
            let [closed, open] = [lens(), open(0.05)].map(|lens| {
                let ground = f64::from(ground.red) * 255.;
                let ink = painted(lens, leaning).into_iter();
                ink.map(|byte| (f64::from(byte) - ground).abs())
                    .sum::<f64>()
            });
            let bolder = open / closed;
            assert!((bolder - 1.).abs() < 0.06, "{across} {down}: {bolder}");
        }
    }
}

/// Each pixel of the picture shows many of a video there, more and more toward
/// the far end.
#[test]
fn a_video_on_a_plane_is_as_smooth_as_everything_else() {
    let [width, height] = [600, 400];
    let bytes = (0..width * height).flat_map(|at| {
        let [x, y] = [at % width, at / width];
        let square = (x / 37 + y / 41) % 2 * 90;
        [x * 160 / width + square, y * 160 / height + square, 60, 255].map(|part| part as u8)
    });
    let format = Format::Color(Alpha::Opaque);
    let frame = Pixels::new([width, height], format, Arc::new(bytes.collect())).unwrap();
    let mut items = Items::default();
    let place = Place {
        across: [0.1, 0., 0.],
        down: [0., 0.1, 0.],
    };
    items.push(place, Kind::Footage(frame));
    let mut painter = painter();
    for (radius, about_down, about_right) in [(0., 20., 0.), (0., 65., 25.), (6., 50., 10.)] {
        let pose = turned([22.3, 12.6, 0.], about_down, about_right);
        let view = view(open(radius), vec![(pose, items.clone())]);
        let every = if radius > 0. { 13 } else { 3 };
        let [most, mean] = view.off(&mut painter, Quality::Finished, every);
        // The outer edge stands out more than any other in these tests.
        assert!(
            most < 28. && mean < 1.5,
            "{radius} {about_down}: {most:.1} {mean:.2}"
        );
    }
}

/// Rays don't look at all planes of a scene. They still find each one that
/// shows something, in the right order.
#[test]
fn many_planes_cover_each_other() {
    let some = |seed: usize| (seed as f64 * 0.754_877_666).fract();
    let size = [330, 210];
    let planes = (0..100).map(|number| {
        let some = |which| some(number * 11 + which);
        let position = [0, 1].map(|axis| f64::from(size[axis]) * (some(axis) * 1.4 - 0.3));
        let pose = turned(
            [position[0], position[1], some(2) * 260. - 200.],
            some(3) * 150. - 75.,
            some(4) * 100. - 50.,
        );
        let [red, green, blue, alpha] = [5, 6, 7, 8].map(|which| some(which) as f32);
        (pose, board(color(red, green, blue, 0.5 + alpha / 2.)))
    });
    let planes: Vec<_> = planes.collect();
    let mut painter = painter();
    for radius in [0., 7.] {
        let lens = Lens {
            pose: Pose::at([165., 105., 400.]),
            projection: 400.,
            radius,
            focus: 420.,
            ..lens()
        };
        let view = View {
            size,
            extent: size.map(f64::from),
            ..view(lens, planes.clone())
        };
        let [most, mean] = view.off(&mut painter, Quality::Finished, 97);
        assert!(most < 25. && mean < 1.5, "{radius}: {most:.1} {mean:.2}");

        // For an open lens that is so much that the device takes turns.
        let picture = view.picture();
        let window = Block { min: [0; 2], size };
        let nodes = Nodes::new(Subject::Picture(&picture), window, &mut painter.cuts);
        let room = Room::of(ROOM);
        let plan = Plan::new(&nodes, window, (Quality::Finished, room), &[]).unwrap();
        let layout = laid_out(&mut painter, &plan, room);
        let turns = (0..layout.works.list.len()).map(|work| layout.works.turns(work));
        let turns = turns.max();
        assert!(radius == 0. || turns > Some(1), "{turns:?}");
    }
}

/// To look at all of these for each ray would keep a device busy for too long.
/// So a pixel follows fewer rays, and still shows the planes.
#[test]
fn hundreds_of_planes_can_cross_each_other() {
    let red = rect([-900., -900.], [900., 900.]);
    let mut items = Items::default();
    items.push(Place::HERE, drawing(red, plain(color(1., 0., 0., 0.02))));
    let planes = (0..300).map(|number| {
        let tilted = f64::from(number) * 0.4 - 60.;
        (turned([48., 32., 0.], tilted, tilted / 3.), items.clone())
    });
    let planes: Vec<_> = planes.collect();
    for lens in [lens(), open(3.)] {
        let view = View {
            size: [16, 16],
            extent: [96., 64.],
            background: Some(color(0., 1., 0., 1.)),
            ..view(lens, planes.clone())
        };
        let painted = paint(&mut painter(), &view.picture(), Quality::Draft);
        for pixel in painted {
            let off = pixel.iter().zip([254, 1, 0, 255]);
            let off = off.map(|(is, should)| is.abs_diff(should));
            assert!(off.max() <= Some(2), "{pixel:?}");
        }
    }
}

/// Planes that face the camera lie on the pixels of the picture, with all that
/// is on them.
#[test]
fn a_plane_that_faces_the_camera_looks_like_a_flat_picture() {
    let mut items = dark();
    let group = items.open();
    let blue = plain(color(0.2, 0.6, 1., 1.));
    items.push(Place::HERE, drawing(dot([12., 28.], 6.), blue));
    let shadow = Shadow {
        sigma: 2.,
        offset: [3., 1.],
        color: color(0., 0., 0., 0.8),
    };
    let about = effects(vec![
        Effect::Blur { sigma: 0.7 },
        Effect::DropShadow(shadow),
    ]);
    items.close(group, Place::HERE, about);
    let glass = items.open();
    let about = Group {
        behind: Some(Behind {
            sigma: 1.5,
            within: Some(rect([30., 4.], [50.2, 34.])),
        }),
        ..Group::default()
    };
    items.close(glass, Place::HERE, about);

    // Half as far away, all is twice as large.
    let pose = Pose::at([26.2, 17.4, 100.]);
    let place = Place {
        across: [2., 0., 48. - (48. - 26.2) * 2.],
        down: [0., 2., 32. - (32. - 17.4) * 2.],
    };
    let mut flat = Picture::of(SIZE, Items::default());
    let view = view(lens(), vec![(pose, items.clone())]);
    flat.scene.background = view.background;
    flat.scene.content = Content::Flat { view: place, items };
    let mut painter = painter();
    let spatial = paint(&mut painter, &view.picture(), Quality::Exact);
    let flat = paint(&mut painter, &flat, Quality::Exact);
    let off = (spatial.iter().flatten().zip(flat.iter().flatten())).map(|(a, b)| a.abs_diff(*b));
    // Their edges are looked at in other points.
    assert!(off.max().unwrap() <= 12);
}

/// A lens sees what lies between two distances, and what is nearer covers what
/// is farther away.
#[test]
fn nearer_planes_cover_farther_ones() {
    let wall = |paint| {
        let mut items = Items::default();
        items.push(
            Place::HERE,
            drawing(rect([-500.; 2], [500.; 2]), plain(paint)),
        );
        items
    };
    let red = color(1., 0., 0., 1.);
    let green = color(0., 1., 0., 1.);
    let blue = color(0., 0., 1., 1.);
    let at = |ahead: f64| Pose::at([48., 32., 200. - ahead]);
    let within = |near, far| Lens {
        near,
        far,
        ..lens()
    };
    let mut painter = painter();
    for (name, lens, planes, shown) in [
        (
            "in order",
            within(1., 999.),
            vec![(at(300.), red), (at(200.), green)],
            [0, 255, 0],
        ),
        (
            "out of order",
            within(1., 999.),
            vec![(at(200.), red), (at(300.), green)],
            [255, 0, 0],
        ),
        (
            "at once",
            within(1., 999.),
            vec![(at(200.), red), (at(200.), green)],
            [0, 255, 0],
        ),
        (
            "too near",
            within(250., 999.),
            vec![(at(300.), red), (at(200.), green)],
            [255, 0, 0],
        ),
        (
            "too far",
            within(1., 250.),
            vec![(at(300.), red), (at(400.), blue)],
            [51, 102, 153],
        ),
        (
            "behind the camera",
            within(1., 999.),
            vec![(at(-50.), red), (at(400.), blue)],
            [0, 0, 255],
        ),
    ] {
        for lens in [lens, Lens { radius: 5., ..lens }] {
            let planes = planes.iter().map(|&(pose, paint)| (pose, wall(paint)));
            let view = View {
                background: Some(color(0.2, 0.4, 0.6, 1.)),
                ..view(lens, planes.collect())
            };
            for color in paint(&mut painter, &view.picture(), Quality::Draft) {
                assert_eq!(color[..3], shown, "{name}");
            }
        }
    }
}

/// A dot far out of focus shows as much light as in focus, however few rays
/// follow it. So do thin lines, which a blur spreads until hardly anything of
/// them can be seen.
#[test]
fn what_is_out_of_focus_keeps_its_light() {
    let bright = |shape, shade| drawing(shape, plain(color(shade, shade, shade, 1.)));
    let mut one = Items::default();
    one.push(Place::HERE, bright(dot([30., 20.], 4.), 1.));
    let mut lines = Items::default();
    lines.push(Place::HERE, bright(rect([-200.; 2], [200.; 2]), 0.05));
    for line in 0..8 {
        let at = 5. + line as f32 * 6.13;
        lines.push(Place::HERE, bright(rect([at, 10.], [at + 0.5, 30.]), 0.9));
    }
    let black = Some(color(0., 0., 0., 1.));
    let mut painter = painter();
    for (items, background) in [(&one, black), (&one, None), (&lines, black)] {
        let mut light = |lens, quality| {
            let view = View {
                background,
                ..view(lens, vec![(Pose::at([18., 12., 0.]), items.clone())])
            };
            let painted = paint(&mut painter, &view.picture(), quality);
            let shades = (painted.iter()).map(|bytes| bytes.map(|byte| f64::from(byte) / 255.));
            shades.map(|shade| change(shade, light)[1]).sum::<f64>()
        };
        let sharp = light(lens(), Quality::Exact);
        for focus in [170., 140., 110.] {
            for quality in [Quality::Draft, Quality::Finished] {
                let blurred = light(Lens { focus, ..open(20.) }, quality) / sharp;
                assert!(
                    (0.95..1.05).contains(&blurred),
                    "{focus} {quality:?} {blurred:.2}"
                );
            }
        }
    }
}

/// Strokes as thin as those of small type, each in another direction.
fn strokes(paint: Color) -> Items {
    let mut items = Items::default();
    for number in 0..12_u8 {
        let number = f32::from(number);
        let (sine, cosine) = (number * 0.7).sin_cos();
        let place = Place {
            across: [cosine, -sine, 8. + (number % 4.) * 13.],
            down: [sine, cosine, 8. + (number / 4.).floor() * 12.],
        };
        let half = 0.25 + number % 5. / 8.;
        items.push(place, drawing(rect([-6., -half], [6., half]), plain(paint)));
    }
    items
}

/// The points of a pixel mix as they are stored, also behind an open lens. So
/// thin strokes are as bold a little out of focus as they are in focus, and only
/// what the lens spreads changes that. Drafts have the same weight.
#[test]
fn thin_strokes_keep_their_weight_while_the_focus_is_pulled() {
    let shade = |shade, alpha| color(shade, shade, shade, alpha);
    let size = [64, 48];
    let pixels: Vec<_> = (0..64 * 48).step_by(5).collect();
    let mut painter = painter();
    for (ground, ink, lean) in [
        (shade(0., 1.), shade(1., 1.), 0_f64),
        (shade(1., 1.), shade(0., 1.), 0.),
        (shade(0., 1.), shade(1., 0.5), 35.),
    ] {
        // Their middle is 200 ahead, and has its own size there.
        let (sine, cosine) = lean.to_radians().sin_cos();
        let pose = Pose {
            position: [32. - 27.5 * cosine, 4., -27.5 * sine],
            axes: [[cosine, 0., sine], [0., 1., 0.], [-sine, 0., cosine]],
        };
        // So far each point is spread to all sides, in pixels.
        for spread in [0., 0.3, 0.8, 1.5, 4., 10.] {
            let lens = Lens {
                pose: Pose::at([32., 24., 200.]),
                focus: 200. / (1. - spread / 20.),
                ..open(20.)
            };
            let view = View {
                size,
                extent: size.map(f64::from),
                background: Some(ground),
                ..view(lens, vec![(pose, strokes(ink))])
            };
            let traced = view.traced_all(&pixels);
            let mut weights = [0.; 2];
            for (number, quality) in [Quality::Draft, Quality::Finished].iter().enumerate() {
                let painted = paint(&mut painter, &view.picture(), *quality);
                // How bright all of it is, and how far each box of 16 x 16
                // pixels is off.
                let mut sums = [0.; 2];
                let mut boxes = [0.; 12];
                for (&at, shade) in pixels.iter().zip(&traced) {
                    let shades = [f64::from(painted[at][1]) / 255., shade[1]];
                    let there = at / 64 / 16 * 4 + at % 64 / 16;
                    boxes[there] += (shades[0] - shades[1]) * 5. / 256.;
                    for (sum, shade) in sums.iter_mut().zip(shades) {
                        *sum += (shade - f64::from(ground.green)).abs();
                    }
                }
                let weight = sums[0] / sums[1];
                weights[number] = weight;
                let off = boxes.iter().fold(0., |off: f64, at| off.max(at.abs())) * 255.;
                assert!(
                    (0.96..1.04).contains(&weight) && off < 4.,
                    "{lean} {spread} {quality:?}: {weight:.3} {off:.1}"
                );
            }
            let [draft, finished] = weights;
            assert!(
                (draft - finished).abs() < 0.04,
                "{lean} {spread}: {draft:.3} {finished:.3}"
            );
        }
    }
}

/// A device rounds the places where it reads. At the very edge of an image, a ray
/// can so meet nothing that still has a square. White in front of white stays
/// white there, too.
#[test]
fn no_pixel_is_lost_where_blurred_planes_end() {
    let some = |seed: usize| (seed as f64 * 0.754_877_666).fract();
    let white = color(1., 1., 1., 1.);
    let mut painter = painter();
    for round in 0..160 {
        let size = [[96, 64], [200, 120]][round % 2];
        let [width, height] = size.map(f64::from);
        let planes = (0..8).map(|number| {
            let some = |which| some(round * 101 + number * 13 + which);
            let mut items = Items::default();
            for number in 0..2 {
                let from = [some(number) * width, some(number + 3) * height].map(|at| at * 0.7);
                let sides = [some(5) * width, some(6) * height].map(|side| side * 0.4 + 3.);
                let to = [0, 1].map(|axis| (from[axis] + sides[axis]) as f32);
                let sheet = rect(from.map(|at| at as f32), to);
                items.push(Place::HERE, drawing(sheet, plain(white)));
            }
            let at = [some(9) * 10., some(10) * 10., some(11) * 200. - 250.];
            let [down, right] = [some(8), some(12)].map(|turn| turn * 60. - 30.);
            (turned(at, down, right), items)
        });
        let lens = Lens {
            pose: Pose::at([width / 2., height / 2., 200.]),
            ..open(25.)
        };
        let view = View {
            size,
            extent: [width, height],
            background: Some(white),
            ..view(lens, planes.collect())
        };
        let quality = [Quality::Draft, Quality::Finished][round / 2 % 2];
        let painted = paint(&mut painter, &view.picture(), quality);
        let lost = painted.iter().position(|pixel| pixel[0] < 254);
        assert!(
            lost.is_none(),
            "{round}: {lost:?} {:?}",
            painted[lost.unwrap()]
        );
    }
}

/// Much of what is close to an open lens is far out of focus. Where all of it
/// together takes too much, the picture is divided, or that is painted smaller.
/// It still looks the same.
#[test]
fn a_floor_close_to_an_open_lens_takes_little_room() {
    // Similar tones, so that it makes no difference how they are averaged.
    let gray = |byte: u8| {
        let part = f32::from(byte) / 255.;
        color(part, part, part, 1.)
    };
    let mut items = Items::default();
    for stripe in 0..40 {
        let at = stripe as f32 * 20.;
        let along = rect([at, 0.], [at + 9., 800.]);
        items.push(Place::HERE, drawing(along, plain(gray(140))));
        let across = rect([0., at], [800., at + 5.]);
        items.push(Place::HERE, drawing(across, plain(gray(60))));
    }
    // Through the middle of the lens, through its rim, and beside it.
    for below in [0., 3.9, 6.] {
        let floor = Pose {
            position: [-352., 32. + below, 600.],
            axes: [[1., 0., 0.], [0., 0., -1.], [0., -1., 0.]],
        };
        let view = View {
            background: Some(gray(100)),
            ..view(open(4.), vec![(floor, items.clone())])
        };
        let picture = view.picture();
        let [plenty, little] = [3_000_000, 300_000].map(|pixels| {
            let mut painter = painter();
            let painted = squeezed(&mut painter, &picture, Quality::Finished, pixels);
            (bytes(&painted.unwrap()), painter.pool.load.most)
        });
        assert!(
            little.1 * 3 < plenty.1,
            "{below}: {} {}",
            little.1,
            plenty.1
        );
        for (one, other) in plenty.0.iter().zip(&little.0) {
            let off = one.iter().zip(other).map(|(a, b)| a.abs_diff(*b));
            assert!(off.max() <= Some(10), "{below}: {one:?} {other:?}");
        }
    }
}

/// Stripes that go into the distance become even, and don't flicker while the
/// camera moves up.
#[test]
fn a_floor_goes_on_to_the_horizon() {
    let mut items = Items::default();
    for stripe in 0..200 {
        let near = stripe as f32 * 20.;
        let white = plain(color(1., 1., 1., 1.));
        items.push(
            Place::HERE,
            drawing(rect([-5000., near], [5000., near + 10.]), white),
        );
    }
    let black = Some(color(0., 0., 0., 1.));
    let mut painter = painter();
    for radius in [0., 1.] {
        for quality in [Quality::Draft, Quality::Finished] {
            let mut means = [0.; 9];
            for height in 0..12 {
                // Its lower side goes away from the camera.
                let floor = Pose {
                    position: [48., 60. + f64::from(height) * 0.37, 190.],
                    axes: [[1., 0., 0.], [0., 0., -1.], [0., -1., 0.]],
                };
                let floor = View {
                    background: black,
                    ..view(open(radius), vec![(floor, items.clone())])
                };
                let painted = paint(&mut painter, &floor.picture(), quality);
                // From a little below the horizon to where stripes can be told
                // apart.
                let rows = painted.chunks(SIZE[0] as usize).skip(36);
                for (mean, row) in means.iter_mut().zip(rows) {
                    let [first, ..] = row[0];
                    let even = row.iter().all(|&[red, ..]| red.abs_diff(first) <= 1);
                    // In a draft the floor itself has only a few samples there.
                    let is_near = quality == Quality::Draft || first.abs_diff(128) <= 24;
                    assert!(even && is_near, "{radius} {quality:?} {height} {row:?}");
                    *mean += f64::from(first) / 12.;
                }
            }
            let near = means.iter().all(|mean| (mean - 128.).abs() <= 9.);
            assert!(near, "{radius} {quality:?} {means:?}");
        }
    }
}
