//! Planes in space, against a tracer that follows very many rays one by one.
use super::*;
use nothing_picture::{Behind, Lens, Plane, Pose, Space};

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
    fn ray(&self, flat: &[Picture], at: [f64; 2], through: [f64; 2]) -> Shade {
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
        met.iter().fold(ground, |below, (_, _, shade)| {
            [0, 1, 2, 3].map(|part| shade[part] + below[part] * (1. - shade[3]))
        })
    }

    /// The average of very many rays. All that pass the opening are averaged as
    /// light, and all points of a pixel as stored colors.
    fn traced(&self, flat: &[Picture], pixel: [u32; 2]) -> Shade {
        let (points, rays) = if self.lens.radius > 0. {
            (4, 80)
        } else {
            (10, 1)
        };
        let mut all = [0.; 4];
        for number in 0..points * points {
            let at = [number % points, number / points];
            let at = [0, 1].map(|axis| {
                f64::from(pixel[axis]) + (f64::from(at[axis]) + 0.5) / f64::from(points)
            });
            let mut sum = [0.; 4];
            for ray in 0..rays {
                // Turned a little for every point, so that these rays don't
                // stand in rows either.
                let away = self.lens.radius * ((f64::from(ray) + 0.5) / f64::from(rays)).sqrt();
                let angle = f64::from(ray) * 2.399963 + f64::from(number);
                let shade = self.ray(flat, at, [away * angle.cos(), away * angle.sin()]);
                add(&mut sum, change(shade, light), f64::from(rays));
            }
            add(&mut all, change(sum, stored), f64::from(points * points));
        }
        all
    }

    /// How far a painted picture is from the traced one, at most and on
    /// average, in 255ths. Looks at every so many pixels.
    fn off(&self, painter: &mut Painter, quality: Quality, every: usize) -> [f64; 2] {
        self.off_from(&paint(painter, &self.picture(), quality), every)
    }

    /// The same for one that is painted already.
    fn off_from(&self, painted: &[[u8; 4]], every: usize) -> [f64; 2] {
        let flat: Vec<_> = (self.planes.iter())
            .map(|(_, items)| Picture::of([800; 2], items.clone()))
            .collect();
        let pixels: Vec<_> = (0..painted.len()).step_by(every).collect();
        let off = |&at: &usize| {
            let [width, _] = self.size;
            let shade = self.traced(&flat, [at as u32 % width, at as u32 / width]);
            let parts = painted[at].iter().zip(shade);
            let parts = parts.map(|(&byte, part)| (f64::from(byte) - part * 255.).abs());
            parts.fold(0., f64::max)
        };
        let off: Vec<_> = std::thread::scope(|scope| {
            let parts = pixels.chunks(pixels.len().div_ceil(8));
            let parts: Vec<_> = parts
                .map(|part| scope.spawn(move || part.iter().map(off).collect::<Vec<_>>()))
                .collect();
            (parts.into_iter())
                .flat_map(|part| part.join().unwrap())
                .collect()
        });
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
        let nodes = Nodes::new(&picture, &window, &mut painter.cuts);
        let plan = Plan::new(&nodes, window, Room::of(ROOM));
        let layout = Layout::new(&plan, Quality::Finished, &mut painter.textures).unwrap();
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
/// follow it.
#[test]
fn what_is_out_of_focus_keeps_its_light() {
    let mut items = Items::default();
    let white = plain(color(1., 1., 1., 1.));
    items.push(Place::HERE, drawing(dot([30., 20.], 4.), white));
    let mut painter = painter();
    for background in [Some(color(0., 0., 0., 1.)), None] {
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

/// So do thin lines on something dark, which a blur spreads until hardly
/// anything of them can be seen.
#[test]
fn thin_lines_out_of_focus_keep_their_light() {
    let mut items = Items::default();
    let mut add = |min, max, shade| {
        let paint = plain(color(shade, shade, shade, 1.));
        items.push(Place::HERE, drawing(rect(min, max), paint));
    };
    let [dark, bright] = [0.05, 0.9];
    add([-200., -200.], [200., 200.], dark);
    for line in 0..4 {
        let at = line as f32 * 7.;
        add([18. + at, 10.], [18.5 + at, 30.], bright);
    }
    let [ground, lines] = [dark, bright].map(|shade| change([shade.into(), 0., 0., 1.], light)[0]);
    let whole = f64::from(SIZE[0] * SIZE[1]);
    let exact = lines * 40. + ground * (whole - 40.);
    let mut painter = painter();
    for focus in [170., 140., 110.] {
        for quality in [Quality::Draft, Quality::Finished] {
            let lens = Lens { focus, ..open(20.) };
            let view = view(lens, vec![(Pose::at([18., 12., 0.]), items.clone())]);
            let painted = paint(&mut painter, &view.picture(), quality);
            let shades = (painted.iter()).map(|bytes| bytes.map(|byte| f64::from(byte) / 255.));
            let kept = shades.map(|shade| change(shade, light)[1]).sum::<f64>() / exact;
            // Where rays hardly spread, they read the image itself, whose thin
            // lines mix as they are stored.
            let least = if focus > 150. { 0.85 } else { 0.97 };
            assert!(
                (least..1.03).contains(&kept),
                "{focus} {quality:?} {kept:.2}"
            );
        }
    }
}

/// Much of what is close to an open lens is far out of focus. Where all of it
/// together takes too much, it is painted smaller, and still looks the same.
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
    let mut painter = painter();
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
        let window = Block {
            min: [0; 2],
            size: picture.size,
        };
        let [plenty, little] = [3_000_000, 300_000].map(|pixels| {
            let painted = squeezed(&mut painter, &picture, Quality::Finished, pixels);
            let nodes = Nodes::new(&picture, &window, &mut painter.cuts);
            let plan = Plan::new(&nodes, window, Room::of(pixels));
            let taken: u64 = plan.images.iter().map(|image| image.block.count()).sum();
            (bytes(&painted.unwrap()), taken)
        });
        assert!(little.1 < 4 * 300_000, "{below}: {}", little.1);
        for (one, other) in plenty.0.iter().zip(&little.0) {
            let off = one.iter().zip(other).map(|(a, b)| a.abs_diff(*b));
            assert!(off.max() <= Some(10), "{below}: {one:?} {other:?}");
        }
    }
}

/// Stripes that go into the distance become even, and don't flicker.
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
    // Its lower side goes away from the camera.
    let floor = Pose {
        position: [48., 62., 190.],
        axes: [[1., 0., 0.], [0., 0., -1.], [0., -1., 0.]],
    };
    let black = Some(color(0., 0., 0., 1.));
    let mut painter = painter();
    for radius in [0., 1.] {
        let floor = View {
            background: black,
            ..view(open(radius), vec![(floor, items.clone())])
        };
        for quality in [Quality::Draft, Quality::Finished] {
            let painted = paint(&mut painter, &floor.picture(), quality);
            // From a little below the horizon to where stripes can be told
            // apart.
            for row in painted.chunks(SIZE[0] as usize).take(45).skip(36) {
                let [first, ..] = row[0];
                let even = row.iter().all(|&[red, ..]| red.abs_diff(first) <= 1);
                assert!(even && first.abs_diff(128) <= 16, "{quality:?} {row:?}");
            }
        }
    }
}
