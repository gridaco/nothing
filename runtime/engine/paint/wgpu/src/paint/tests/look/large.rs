//! Looks with much to read: in groups that are far larger than the picture, and
//! with little room.
use super::*;
use crate::paint::tests::{
    endless::room,
    space::{self, View, lens, open, turned, view},
    windows::{self, CORNERS},
};
use nothing_picture::{Lens, Pose};

/// A picture is painted in parts if it has little room. Nobody sees where one
/// ends, wherever a shader reads.
#[test]
fn windows_with_looks_fit_together() {
    let mut painter = painter();
    let wave = |size| look(WAVE, &numbers([size]), size.abs());
    let blur = |sigma| Effect::Blur { sigma };
    let flip = || look(FLIP, &numbers([360.]), 0.);
    for (seed, steps, far) in [
        (0, vec![wave(12.)], 5),
        (1, vec![wave(12.), blur(3.), wave(-5.)], 5),
        (2, vec![blur(6.), look(KEEP, &[], 0.)], 5),
        // These read on the other side of the picture. Where nothing is soft,
        // some corners in it are as different as without a look.
        (0, vec![blur(12.), flip()], 5),
        (0, vec![flip()], CORNERS),
    ] {
        let inside = windows::picture(seed);
        let whole = u64::from(inside.size[0] * inside.size[1]);
        let mut items = Items::default();
        let open = items.open();
        items.push(Place::HERE, Kind::Scene(Shared::new(inside.scene.clone())));
        items.close(open, Place::HERE, effects(steps));
        let picture = Picture::of(inside.size, items);
        let one = paint(&mut painter, &picture, Quality::Draft);
        for parts in [2, 5] {
            let other = squeezed(&mut painter, &picture, Quality::Draft, whole / parts);
            let (count, most) = apart(&one, &bytes(&other.unwrap()));
            // More of them are in software.
            let far = if coarse() > 0. { CORNERS } else { far };
            assert!(
                most <= far,
                "{seed} in {parts}: {count} are off by up to {most}"
            );
        }
    }
}

/// A corner looks as it does in the whole picture, whatever comes in from
/// outside of it. The rest stays empty.
#[test]
fn a_corner_can_be_painted_alone() {
    let mut painter = painter();
    let blur = |sigma| Effect::Blur { sigma };
    let flip = look(FLIP, &numbers([360.]), 0.);
    for (seed, steps) in (0..).zip([vec![], vec![blur(12.)], vec![blur(3.), flip]]) {
        let inside = windows::picture(seed);
        let scene = Kind::Scene(Shared::new(inside.scene));
        let items = grouped(Place::HERE, effects(steps), vec![(Place::HERE, scene)]);
        let picture = Picture::of(inside.size, items);
        let whole = paint(&mut painter, &picture, Quality::Draft);
        for corner in [[90, 70], [1, 260], [1000, 55]] {
            let painted = painter.paint_corner(&picture, corner, Quality::Draft, "test");
            let painted = bytes(&painted.unwrap());
            let lines = whole.chunks(inside.size[0] as usize).zip(0..);
            let expected = lines.flat_map(|(line, y)| {
                let pixels = line.iter().zip(0..);
                pixels.map(move |(pixel, x)| {
                    let is_inside = x < corner[0] && y < corner[1];
                    if is_inside { *pixel } else { [0; 4] }
                })
            });
            let (count, most) = apart(&painted, &expected.collect::<Vec<_>>());
            assert!(
                count < 100 && most <= CORNERS,
                "{seed} {corner:?}: {count} are off by up to {most}"
            );
        }
    }
}

/// A picture in 8K has four times the pixels that an image has room for. A look
/// still finds all of it as fine as it is, on a group and on a camera.
#[test]
fn a_look_finds_all_of_a_large_picture() {
    let mut painter = painter();
    let flip = || look(FLIP, &numbers([360.]), 0.);
    let wave = || look(WAVE, &numbers([12.]), 12.);
    let blur = |sigma| Effect::Blur { sigma };
    let twice = Place {
        across: [2., 0., 0.],
        down: [0., 2., 0.],
    };
    let lists = [
        vec![flip()],
        vec![blur(0.8), flip()],
        vec![wave(), flip()],
        vec![wave(), blur(3.), flip(), wave()],
    ];
    for (seed, steps) in (0..).zip(lists) {
        for on_camera in [false, true] {
            let mut inside = windows::picture(seed);
            let size = inside.size.map(|side| side * 2);
            let mut about = Group::default();
            if on_camera {
                inside.scene.effects = steps.clone();
            } else {
                about = effects(steps.clone());
            }
            let scene = Kind::Scene(Shared::new(inside.scene));
            let picture = Picture::of(size, grouped(twice, about, vec![(Place::HERE, scene)]));
            let one = paint(&mut painter, &picture, Quality::Draft);
            for parts in [2, 3] {
                // Little room for pixels, but not for what is on them.
                let mut room = Room::of(u64::from(size[0] * size[1]) / parts);
                room.corners = ROOM as usize;
                let other = within(&mut painter, &picture, Quality::Draft, room);
                let (count, most) = apart(&one, &bytes(&other.unwrap()));
                // Some pixels at slanted edges are, wherever a window ends.
                assert!(
                    count < 100 && most <= 24,
                    "{seed} {on_camera} in {parts}: {count} are off by up to {most}"
                );
            }
        }
    }
}

/// Four boards that meet at a point.
pub(super) fn boards(size: f32, [x, y]: [f32; 2]) -> Vec<(Place, Kind)> {
    let inks = [
        color(0.8, 0.2, 0.4, 1.),
        color(0.2, 0.6, 0.4, 1.),
        color(0.2, 0.4, 0.8, 0.6),
        color(0.8, 0.8, 0.2, 1.),
    ];
    let corners = [
        ([-size, -size], [x, y]),
        ([x, -size], [size, y]),
        ([-size, y], [x, size]),
        ([x, y], [size, size]),
    ];
    let boards = corners.into_iter().zip(inks).map(|((from, to), ink)| {
        let kind = drawing(rect(from, to), plain(ink));
        (Place::HERE, kind)
    });
    boards.collect()
}

/// What pixels show of them. None of it lies in the middle of two steps, where
/// devices round either way.
const BOARDS: [[u8; 4]; 4] = [
    [204, 51, 102, 255],
    [51, 153, 102, 255],
    [31, 61, 122, 153],
    [204, 204, 51, 255],
];

/// A group that is far larger than the picture. A look can read any of it, and
/// what lies far away is painted coarser.
#[test]
fn a_look_reads_far_outside_of_the_picture() {
    let mut painter = painter();
    let mut read = |size, middle, by: [f32; 2], before: &[Effect]| {
        let mut steps = before.to_vec();
        steps.push(look(SHIFT, &numbers(by), 0.));
        let items = grouped(Place::HERE, effects(steps), boards(size, middle));
        finished(&mut painter, items, Quality::Draft)
    };
    for before in [
        vec![],
        vec![Effect::Blur { sigma: 0.7 }],
        vec![look(KEEP, &[], 0.)],
    ] {
        // Not so far away, everything is still where it was.
        for by in [[400., 300.], [-450., 200.]] {
            let far = read(1e3, [by[0] + 40., by[1] + 30.], by, &before);
            for (at, color) in [[20, 12], [60, 12], [20, 50], [60, 50]].iter().zip(BOARDS) {
                assert_eq!(
                    far[at[1] * SIZE[0] as usize + at[0]],
                    color,
                    "{by:?} {at:?}"
                );
            }
        }
        for size in [1e4, 1e6, 3e7] {
            let ways = [[-1., -1.], [1., -1.], [-1., 1.], [1., 1.]];
            for (way, color) in ways.into_iter().zip(BOARDS) {
                let by = way.map(|by| by * f32::min(size / 2., 1.5e7));
                let far = read(size, [0.; 2], by, &before);
                assert!(
                    far.iter().all(|pixel| *pixel == color),
                    "{size} {by:?}: {:?}",
                    far[0]
                );
            }
        }
    }
}

/// The way there and back again, with a blur between, is no way at all. If there
/// isn't enough room, that is less exact farther away, but something is there.
#[test]
fn there_is_always_room_for_a_group_right_in_front_of_a_camera() {
    let mut painter = painter();
    let pixels = u64::from(SIZE[0] * SIZE[1]);
    let much = 8_650_000;
    for scale in [1_f32, 7., 150.] {
        // In pixels.
        for by in [[1.2, -0.7], [16., -9.], [900., 700.]] {
            let place = Place {
                across: [scale, 0., 42. - scale * 200.].map(f64::from),
                down: [0., scale, 34. - scale * 100.].map(f64::from),
            };
            let there = by.map(|by| by / scale);
            let steps = vec![
                look(SHIFT, &numbers(there), 0.),
                Effect::Blur { sigma: 2. / scale },
                look(SHIFT, &numbers(there.map(|by| -by)), 0.),
            ];
            let group = grouped(place, effects(steps), boards(2000., [200., 100.]));
            let picture = Picture::of(SIZE, group);
            for room in [much, pixels * 2, pixels, pixels / 2, pixels / 5] {
                let shown = squeezed(&mut painter, &picture, Quality::Draft, room);
                let shown = bytes(&shown.unwrap());
                let is_fine = by[0] < 2. || by[0] < 20. && room == much;
                for (at, color) in [[8, 6], [75, 6], [8, 60], [75, 60]].iter().zip(BOARDS) {
                    let is = shown[at[1] * SIZE[0] as usize + at[0]];
                    let far = (0..4).map(|part| is[part].abs_diff(color[part])).max();
                    assert!(
                        is[3] >= 151 && (!is_fine || far <= Some(2)),
                        "{scale} {by:?} {room}: {at:?} is {is:?}, not {color:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_larger_group_takes_no_more_room() {
    let mut painter = painter();
    let mut takes = |size| {
        let steps = vec![
            look(WAVE, &numbers([30.]), 0.),
            Effect::Blur { sigma: 5. },
            look(WAVE, &numbers([-20.]), 0.),
        ];
        let group = grouped(Place::HERE, effects(steps), boards(size, [500., 300.]));
        room(&mut painter, &Picture::of([1000, 700], group))
    };
    let first = takes(2e3);
    for size in [1e4, 1e6, 1e9] {
        let now = takes(size);
        assert!(now * 5 < first * 6, "{size}: {now} after {first}");
    }
}

/// A look can reach as far as a number goes, what it changes can be as large, and
/// a deep zoom takes every edge far away. The picture is full of it then, also
/// on a plane.
#[test]
fn nothing_is_too_far_out_for_a_look() {
    let mut painter = painter();
    let shape = |size: f32| {
        vec![(
            Place::HERE,
            drawing(rect([-size; 2], [size; 2]), plain(INK)),
        )]
    };
    let fill = |reach| look(FILL, &[Value::Color(INK)], reach);
    let read = || vec![look(READ, &[], 0.)];
    let around = |steps| grouped(Place::HERE, effects(steps), shape(3.));
    let tilted = |items| {
        let pose = turned([40., 30., 0.], 50., 35.);
        view(lens(), vec![(pose, items)]).picture()
    };
    // None of these planes ends in the picture.
    let mut plain = |picture| paint(&mut painter, &picture, Quality::Draft);
    let full = |size| grouped(Place::HERE, Group::default(), shape(size));
    let flat_expected = plain(Picture::of(space::SIZE, full(1e3)));
    let tilted_expected = plain(tilted(full(1e6)));
    for far in [1.6e7, 1.7e7, 1e9, 2.1e9, 2.2e9, 1e12, 1e20, f32::MAX] {
        let zoom = Place {
            across: [far.min(1e12).into(), 0., 0.],
            down: [0., far.min(1e12).into(), 0.],
        };
        for (name, items) in [
            ("reaches far", around(vec![fill(far)])),
            ("reaches far twice", around(vec![fill(far), fill(far)])),
            (
                "is large",
                grouped(Place::HERE, effects(read()), shape(far)),
            ),
            ("is near", grouped(zoom, effects(read()), shape(1e3))),
        ] {
            let flat = Picture::of(space::SIZE, items.clone());
            for (picture, expected) in [(flat, &flat_expected), (tilted(items), &tilted_expected)] {
                let shown = paint(&mut painter, &picture, Quality::Draft);
                let (count, most) = apart(&shown, expected);
                assert!(count == 0, "it {name}, {far}: {count} are off by {most}");
            }
        }
    }
}

/// A floor that goes to the horizon, in front of a lens.
fn floor(radius: f64, items: Items) -> View {
    let pose = Pose {
        position: [0., 80., 0.],
        axes: [[1., 0., 0.], [0., 0., -1.], [0., -1., 0.]],
    };
    let lens = Lens {
        far: 1e6,
        ..open(radius)
    };
    view(lens, vec![(pose, items)])
}

fn lanes() -> Vec<(Place, Kind)> {
    let lane = |number: i32| {
        let left = (number * 12) as f32;
        let shape = rect([left, -190.], [left + 6., 1e6]);
        (Place::HERE, drawing(shape, plain(INK)))
    };
    (-12..20).map(lane).collect()
}

/// What pixels show of it through a closed lens, by very many points. The scene
/// stands there [`close`].
fn exact_floor(scale: f64, by: [f64; 2]) -> Vec<Shade> {
    const MANY: u32 = 32;
    let [width, height] = space::SIZE.map(f64::from);
    let is_lane = |[x, y]: [f64; 2]| {
        let x = (x - width / 2.) / scale + by[0];
        let y = (y - height / 2.) / scale + by[1];
        // The floor lies 48 units below the lens.
        let ahead = 48. * 200. / y;
        let across = 48. + x / 200. * ahead;
        let is_there = (10. ..1e6).contains(&ahead) && (-144. ..240.).contains(&across);
        is_there && across.rem_euclid(12.) < 6.
    };
    let wall = [0.1, 0.15, 0.3, 1.];
    let ink = [INK.red, INK.green, INK.blue, INK.alpha].map(f64::from);
    let pixel = |at: u32| {
        let corner = [at % space::SIZE[0], at / space::SIZE[0]];
        let points = (0..MANY * MANY).filter(|number| {
            let part = [number % MANY, number / MANY].map(|part| f64::from(part) + 0.5);
            is_lane([0, 1].map(|axis| f64::from(corner[axis]) + part[axis] / f64::from(MANY)))
        });
        let share = points.count() as f64 / f64::from(MANY * MANY);
        [0, 1, 2, 3].map(|part| ink[part] * share + wall[part] * (1. - share))
    };
    (0..space::SIZE[0] * space::SIZE[1]).map(pixel).collect()
}

/// It takes the painter many images to show all of that floor. A look on it, or
/// on all of the scene, changes none of them.
///
/// Right below the horizon a pixel of such an image holds several lanes. How
/// much of them it shows depends on where its points lie, and in software they
/// lie elsewhere for a look. Moving all lanes by half a unit does as much. So
/// there both only have to be as near to the exact floor.
#[test]
fn a_look_can_go_to_the_horizon() {
    let mut painter = painter();
    let exact = exact_floor(1., [0.; 2]);
    let [width, height] = space::SIZE.map(|side| side as usize);
    let horizon = || height / 2 * width..(height / 2 + 1) * width;
    let scene = |radius, about| {
        let floor = floor(radius, grouped(Place::HERE, about, lanes()));
        Kind::Scene(Shared::new(floor.picture().scene))
    };
    let on_it = |radius, _, steps| placed(Place::HERE, scene(radius, effects(steps)));
    let on_all = |radius, scale, steps| {
        let inside = vec![(Place::HERE, scene(radius, Group::default()))];
        grouped(close(scale, [0.; 2]), effects(steps), inside)
    };
    for radius in [0., 20.] {
        type Setting<'a> = &'a dyn Fn(f64, f32, Vec<Effect>) -> Items;
        let settings: [(Setting<'_>, f32, f64); 3] =
            [(&on_it, 1., 3.), (&on_all, 1., 0.), (&on_all, 30., 2.)];
        for (number, (setting, scale, most)) in settings.into_iter().enumerate() {
            let mut painted = |steps| {
                let picture = Picture::of(space::SIZE, setting(radius, scale, steps));
                let takes = room(&mut painter, &picture);
                (paint(&mut painter, &picture, Quality::Finished), takes)
            };
            let (without, less) = painted(vec![]);
            let (mut shown, more) = painted(vec![look(READ, &[], 0.)]);
            if is_software(&device().0) && radius == 0. && number == 0 {
                let [one, other] =
                    [&shown, &without].map(|one| mean(&one[horizon()], &exact[horizon()]));
                assert!(one < other + 1., "{one} after {other}");
                shown[horizon()].copy_from_slice(&without[horizon()]);
            }
            let (count, far) = apart(&shown, &without);
            assert!(
                f64::from(far) <= most + coarse(),
                "{radius}, {number}: {count} are off by up to {far}"
            );
            let room = less * 2 + 4_000_000;
            assert!(more < room, "{radius}, {number}: {more} after {less}");
        }
    }
}

/// A look reads each part of a floor by itself. What that takes comes one after
/// another, so it isn't much more than for the floor alone. The picture isn't
/// divided for it, because each window would find something else far away.
#[test]
fn a_look_on_a_floor_takes_little_more_memory() {
    for radius in [0., 4.] {
        let painted = |steps, room| {
            let view = View {
                size: space::SIZE.map(|side| side * 8),
                scale: 8.,
                ..floor(radius, grouped(Place::HERE, effects(steps), lanes()))
            };
            let mut painter = painter();
            let painted = within(&mut painter, &view.picture(), Quality::Finished, room);
            (bytes(&painted.unwrap()), painter.pool.load.most)
        };
        let wave = || vec![look(WAVE, &numbers([90.]), 0.)];
        let mut room = Room::of(8_650_000);
        let (_, without) = painted(vec![], room);
        let (shown, much) = painted(wave(), room);
        room.bytes = without / 2 * 3;
        let (again, less) = painted(wave(), room);
        assert!(shown == again, "{radius}");
        assert!(
            less <= room.bytes && room.bytes < much,
            "{radius}: {less} of {much}, and {without} without a look"
        );
    }
}

/// The scene at a scale, so that the middle of a picture shows the point which
/// lies so far beside the middle of the scene.
fn close(scale: f32, by: [f32; 2]) -> Place {
    let [x, y] = [0, 1].map(|axis| {
        let middle = space::SIZE[axis] as f32 / 2.;
        middle - (middle + by[axis]) * scale
    });
    Place {
        across: [scale, 0., x].map(f64::from),
        down: [0., scale, y].map(f64::from),
    }
}

/// How far a picture is from the exact one on average, in 255ths.
fn mean(shown: &[[u8; 4]], exact: &[Shade]) -> f64 {
    let off = shown.iter().zip(exact).map(|(shown, exact)| {
        let parts = shown.iter().zip(exact);
        let parts = parts.map(|(byte, part)| (f64::from(*byte) - part * 255.).abs());
        parts.fold(0., f64::max)
    });
    off.sum::<f64>() / shown.len() as f64
}

/// What lies beside the picture is there for a look, as if the camera had looked
/// at it.
#[test]
fn a_look_finds_planes_beside_the_picture() {
    let mut painter = painter();
    for radius in [0., 20.] {
        for (scale, by) in [
            (3., [5., 5.]),
            (3., [30., 10.]),
            (30., [0.5, 0.3]),
            (30., [-0.7, 0.2]),
        ] {
            let mut painted = |by, steps| {
                let floor = floor(radius, grouped(Place::HERE, Group::default(), lanes()));
                let floor = Kind::Scene(Shared::new(floor.picture().scene));
                let inside = vec![(Place::HERE, floor)];
                let items = grouped(close(scale, by), effects(steps), inside);
                let picture = Picture::of(space::SIZE, items);
                paint(&mut painter, &picture, Quality::Finished)
            };
            let there = painted(by, vec![]);
            let shown = painted([0.; 2], vec![look(SHIFT, &numbers(by), 0.)]);
            let (_, most) = apart(&shown, &there);
            let exact = exact_floor(scale.into(), by.map(f64::from));
            let [one, other] = [&shown, &there].map(|one| mean(one, &exact));
            if radius > 0. {
                assert!(most <= 12, "{scale} {by:?}: off by up to {most}");
            } else {
                assert!(one < 2. * other + 1., "{scale} {by:?}: {one} after {other}");
            }
        }
    }
}
