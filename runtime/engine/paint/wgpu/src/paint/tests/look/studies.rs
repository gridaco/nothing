//! What a look reads is painted before the window, as a picture of its own, if a
//! window has no room for all of it. So a look finds the same, however little
//! room there is.
use super::{large::boards, *};
use crate::{
    paint::tests::{
        space::{lens, open, turned, view},
        windows,
    },
    sheet::LONGEST,
};
use nothing_picture::{Behind, Lens, Pose};

/// Something that fills a picture.
struct Shot {
    name: &'static str,
    size: [u32; 2],
    inside: Inside,
    scale: u32,
}

enum Inside {
    /// This adds all of it to a flat scene.
    Flat(fn(&mut Items)),
    Space(Shared<Scene>),
}

impl Shot {
    /// What these steps make of it, on a group around everything and on the
    /// camera.
    fn picture(&self, on_group: &[Effect], on_camera: &[Effect]) -> Picture {
        let grouped = |add: &dyn Fn(&mut Items)| {
            let mut items = Items::default();
            let open = items.open();
            add(&mut items);
            items.close(open, Place::HERE, effects(on_group.to_vec()));
            Picture::of(self.size, items).scene
        };
        let effects = on_camera.to_vec();
        let scene = match &self.inside {
            Inside::Flat(add) => Scene {
                effects,
                ..grouped(add)
            },
            Inside::Space(scene) => {
                let seen = Shared::new(Scene {
                    effects,
                    ..(**scene).clone()
                });
                grouped(&|items| items.push(Place::HERE, Kind::Scene(seen.clone())))
            }
        };
        let scale = self.scale as f32;
        let place = Place {
            across: [scale, 0., 0.],
            down: [0., scale, 0.],
        };
        let size = self.size.map(|side| side * self.scale);
        Picture::of(size, placed(place, Kind::Scene(Shared::new(scene))))
    }

    fn painted(&self, painter: &mut Painter, picture: &Picture, room: Room) -> Vec<[u8; 4]> {
        let painted = within(painter, picture, Quality::Draft, room);
        bytes(&painted.unwrap_or_else(|error| panic!("{}: {error}", self.name)))
    }
}

/// Things of many kinds, on a ground that goes on past the picture. Without that
/// some colors could be brighter than their alpha.
fn everything(items: &mut Items) {
    let ground = plain(color(0.2, 0.3, 0.25, 1.));
    items.push(Place::HERE, drawing(rect([-20.; 2], [380., 260.]), ground));
    let scene = windows::picture(1).scene;
    items.push(Place::HERE, Kind::Scene(Shared::new(scene)));
}

/// Shots like those in films. To paint them takes more than their own pixels:
/// what is soft reads some around them, and planes have pixels of their own.
fn shots() -> Vec<Shot> {
    let flat = |name, add| Shot {
        name,
        size: windows::picture(1).size,
        inside: Inside::Flat(add),
        scale: 1,
    };
    let spatial = |name, lens: Lens, pose: Pose| {
        let items = grouped(Place::HERE, Group::default(), boards(400., [40., 30.]));
        let Picture { size, scene, .. } = view(lens, vec![(pose, items)]).picture();
        Shot {
            name,
            size,
            inside: Inside::Space(Shared::new(scene)),
            scale: 4,
        }
    };
    fn card() -> Kind {
        drawing(rect([150., 90.], [220., 170.3]), plain(INK))
    }
    let floor = turned([10., 60., 0.], 80., 0.);
    vec![
        flat("a soft background", |items| {
            let open = items.open();
            everything(items);
            items.close(open, Place::HERE, effects(vec![Effect::Blur { sigma: 9. }]));
            items.push(Place::HERE, card());
        }),
        flat("frosted glass", |items| {
            everything(items);
            let open = items.open();
            items.push(Place::HERE, card());
            let glass = Group {
                behind: Some(Behind {
                    sigma: 7.,
                    within: Some(rect([20., 16.], [340., 220.3])),
                }),
                ..Group::default()
            };
            items.close(open, Place::HERE, glass);
        }),
        spatial("a wall", lens(), turned([10., 5., -100.], 0., 0.)),
        spatial("a steep wall", lens(), turned([10., 5., -100.], 60., 20.)),
        spatial("a floor out of focus", open(6.), floor),
    ]
}

/// Whatever there is room for without a look has room with some, and is the
/// same.
#[test]
fn a_shot_is_the_same_through_a_look() {
    let mut painter = painter();
    for shot in shots() {
        let flip = [look(FLIP, &numbers([shot.size[0] as f32]), 0.)];
        let twice = [flip[0].clone(), flip[0].clone()];
        let plain = shot.picture(&[], &[]);
        let [width, height] = plain.size;
        for parts in [1, 4] {
            let room = Room::of(u64::from(width * height) / parts);
            let plain = shot.painted(&mut painter, &plain, room);
            let rows = plain.chunks(width as usize);
            let mirrored: Vec<_> = rows.flat_map(|row| row.iter().rev().copied()).collect();
            for (on_group, on_camera, expected) in [
                (&[][..], &flip[..], &mirrored),
                (&flip, &[], &mirrored),
                // Each finds what the one before it leaves.
                (&[], &twice, &plain),
                (&flip, &flip, &plain),
            ] {
                let picture = shot.picture(on_group, on_camera);
                let shown = shot.painted(&mut painter, &picture, room);
                let (count, most) = apart(&shown, expected);
                let (name, steps) = (shot.name, [on_group.len(), on_camera.len()]);
                // The device rounds corners, and these windows start elsewhere.
                // So one of 64 points can lie on the other side of an edge.
                assert!(
                    f64::from(most) <= 1. + coarse() || count <= 2 && most <= 4,
                    "{name} in {parts}, {steps:?}: {count} are off by up to {most}"
                );
            }
        }
    }
}

/// A texture can be as wide as the widest frame, but not wider. A scene that
/// fills the frame can end a bit past it, because numbers round.
#[test]
fn the_widest_frame_is_the_same_through_a_look() {
    let mut painter = painter();
    let size = [LONGEST, 40];
    for units in [2048., 1920.] {
        let picture = |steps: &[Effect]| {
            let mut items = Items::default();
            let ground = plain(color(0.2, 0.3, 0.25, 1.));
            items.push(Place::HERE, drawing(rect([0.; 2], [units, 20.]), ground));
            for line in 0..units as u32 / 7 {
                let at = line as f32 * 7. + 2.;
                let line = rect([at, 1.], [at + 1.3, 8.]);
                items.push(Place::HERE, drawing(line, plain(INK)));
            }
            let scene = Scene {
                effects: steps.to_vec(),
                ..Picture::of([units as u32, 20], items).scene
            };
            let scale = LONGEST as f32 / units;
            let place = Place {
                across: [scale, 0., 0.],
                down: [0., scale, 0.],
            };
            Picture::of(size, placed(place, Kind::Scene(Shared::new(scene))))
        };
        let room = Room::of(u64::from(size[0] * size[1]) / 4);
        let mut painted = |steps: &[Effect]| {
            let painted = within(&mut painter, &picture(steps), Quality::Draft, room);
            bytes(&painted.unwrap())
        };
        let flip = look(FLIP, &numbers([units]), 0.);
        let (plain, shown) = (painted(&[]), painted(&[flip]));
        let rows = plain.chunks(LONGEST as usize);
        let mirrored: Vec<_> = rows.flat_map(|row| row.iter().rev().copied()).collect();
        let (count, most) = apart(&shown, &mirrored);
        assert!(
            f64::from(most) <= 1. + coarse(),
            "{units}: {count} are off by up to {most}"
        );
    }
}

/// A plane full of cards.
fn cards(name: &'static str, pose: Pose) -> Shot {
    let mut items = Items::default();
    let ground = plain(color(0.8, 0.75, 0.6, 1.));
    items.push(Place::HERE, drawing(rect([-400.; 2], [400.; 2]), ground));
    for at in 0..60 * 60 {
        let [x, y] = [(at % 60) * 7, (at / 60) * 5].map(|at| at as f32);
        let [left, top] = [x - 210., y - 150.];
        let card = rect([left, top], [left + 4.3, top + 2.7]);
        items.push(Place::HERE, drawing(card, plain(INK)));
    }
    let Picture { size, scene, .. } = view(lens(), vec![(pose, items)]).picture();
    Shot {
        name,
        size,
        inside: Inside::Space(Shared::new(scene)),
        scale: 1,
    }
}

/// If a picture shows only a part of a scene, a look can still read all of that.
/// Planes in it stay as fine as without a look.
///
/// Where a picture is divided changes a plane a bit that stands aslant. So a look
/// may change it as much as that does.
#[test]
fn planes_that_go_on_past_a_picture_stay_as_fine() {
    let mut painter = painter();
    let wall = [10., 5., -100.];
    for (name, pose, is_even) in [
        ("a wall", turned(wall, 0., 0.), true),
        ("a steep wall", turned(wall, 60., 20.), false),
        ("a floor", turned([10., 60., 0.], 80., 0.), false),
    ] {
        let mut shot = cards(name, pose);
        for (scale, parts, times) in [
            (4, [1, 4], 1),
            (8, [2, 2], 2),
            // For all that is seen here, an image would be longer than any can
            // be. The second time, there is room for everything else.
            (48, [1, 32], 2),
            (48, [1, 32], 16),
        ] {
            shot.scale = scale;
            let mut painted = |steps: &[Effect], rows, times| {
                let mut picture = shot.picture(&[], steps);
                let [width, height] = [0, 1].map(|axis| picture.size[axis] / parts[axis]);
                picture.size = [width, height + rows];
                // There is room for what a look needs around the picture, too.
                let room = Room::of(u64::from((width + 24) * (height + 24)) * times);
                let mut painted = shot.painted(&mut painter, &picture, room);
                painted.truncate((width * height) as usize);
                painted
            };
            let plain = painted(&[], 0, times);
            let read = painted(&[look(READ, &[], 0.)], 0, times);
            if is_even {
                let (count, most) = apart(&read, &plain);
                assert!(
                    f64::from(most) <= 1. + coarse(),
                    "{name} {scale}, {times}: {count} are off by up to {most}"
                );
                continue;
            }
            let off = |shown: Vec<[u8; 4]>| {
                let off = shown.iter().zip(&plain).map(|(one, other)| {
                    let off = one.iter().zip(other).map(|(a, b)| a.abs_diff(*b));
                    f64::from(off.max().unwrap_or(0))
                });
                off.sum::<f64>() / plain.len() as f64
            };
            let others = [painted(&[], 10, times), painted(&[], 0, times * 2)];
            let (read, divided) = (off(read), others.map(off).into_iter().fold(0., f64::max));
            assert!(
                read <= divided * 1.5,
                "{name} {scale}, {times}: {read}, and {divided} if it is divided elsewhere"
            );
        }
    }
}

/// If there is no room for what is painted before, each window has the part that
/// it shows itself.
#[test]
fn a_shot_shows_through_a_look_without_studies() {
    let mut painter = painter();
    for mut shot in shots() {
        // Around a small window there is more than it shows.
        shot.scale *= 2;
        let read = [look(READ, &[], 0.)];
        let [plain, read] = [&[][..], &read].map(|steps| shot.picture(&[], steps));
        let [width, height] = plain.size;
        let mut room = Room::of(u64::from(width * height));
        room.studies = 0;
        let [plain, read] = [plain, read].map(|it| shot.painted(&mut painter, &it, room));
        // What is out of focus gets softer to save room, so its edges are a bit
        // wider.
        let off = plain.iter().zip(&read).filter(|(one, other)| {
            let off = one.iter().zip(*other).map(|(a, b)| a.abs_diff(*b));
            off.max() > Some(8)
        });
        let off = off.count();
        assert!(off * 50 < plain.len(), "{}: {off} are off", shot.name);
    }
}
