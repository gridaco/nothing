//! Pictures with very much on them.
use super::{random::Random, *};
use crate::{cut::Cut, fill::Corner};

fn leaf() -> Outline {
    Outline::Ellipse(Bounds {
        min: [-6., -2.],
        max: [6., 2.],
    })
}

/// So many leaves all over a picture, and as many again in a corner of it. Half
/// as many cast a shadow, and the others are softened by `sigma` pixels.
fn leaves(count: usize, sigma: f32) -> Picture {
    let mut random = Random(7);
    let mut some = |items: &mut Items, count: usize, [width, height]: [f32; 2]| {
        for _ in 0..count {
            let mut next = || random.between(0., 1.);
            let (sin, cos) = (next() * 6.).sin_cos();
            let place = Place {
                across: [cos, -sin, next() * width],
                down: [sin, cos, next() * height],
            };
            let ink = plain(color(next(), next(), next(), 0.7));
            items.push(place, drawing(Shared::new(leaf()), ink));
        }
    };
    let mut items = Items::default();
    some(&mut items, count, [300., 200.]);
    some(&mut items, count, [30., 20.]);
    let shadow = Shadow {
        sigma: 0.,
        offset: [5.3, 3.8],
        color: color(0., 0., 0.4, 0.8),
    };
    for effect in [Effect::DropShadow(shadow), Effect::Blur { sigma }] {
        let open = items.open();
        some(&mut items, count / 2, [300., 200.]);
        items.close(open, Place::HERE, effects(vec![effect]));
    }
    Picture::of([300, 200], items)
}

/// How many corners all of them have.
fn corners(count: usize) -> usize {
    Cut::new(&leaf(), 1. / 64., None).corners.len() * 3 * count
}

/// More than one buffer holds lies in several.
#[test]
fn no_buffer_has_to_hold_all_corners() {
    let picture = leaves(800, 4.);
    let one = paint(&mut painter(), &picture, Quality::Draft);
    let most = corners(800) / 10;
    let small = device_with(wgpu::Limits {
        max_buffer_size: (most * size_of::<Corner>()) as u64,
        ..Default::default()
    });
    let mut painter = Painter::new(&small.0, &small.1);
    let other = painter.paint(&picture, Quality::Draft, "test").unwrap();
    assert!(bytes_on(&small, &other) == one);
}

/// A window that shows too much is divided, even if all images have room.
#[test]
fn a_window_can_be_too_crowded() {
    let mut painter = painter();
    let mut tried = |count: usize| {
        let picture = leaves(count, 1.5);
        let painted = painter.paint(&picture, Quality::Draft, "test").unwrap();
        let to = Destination {
            name: "test",
            view: painted.create_view(&Default::default()),
        };
        let whole = Block {
            min: [0; 2],
            size: picture.size,
        };
        let (window, room) = ((whole, None), Room::of(120_000));
        painter.window(&picture, window, Quality::Draft, room, (&to, true))
    };
    assert_eq!([20, 800].map(&mut tried), [Ok(()), Err(TooMuch::Things)]);
}

/// More takes more turns, and looks the same.
#[test]
fn a_crowded_picture_takes_turns() {
    let mut painter = painter();
    for sigma in [1.5, 90.] {
        let picture = leaves(800, sigma);
        let one = paint(&mut painter, &picture, Quality::Draft);
        // First the leaves are too many only for the whole picture. Then they
        // are too many for the smallest windows, too.
        for pixels in [120_000, 20_000] {
            let other = squeezed(&mut painter, &picture, Quality::Draft, pixels);
            let off = one.iter().zip(bytes(&other.unwrap())).map(|(one, other)| {
                let parts = one.iter().zip(other).map(|(a, b)| a.abs_diff(b));
                parts.max().unwrap_or(0)
            });
            let far: Vec<_> = off.filter(|&off| off > 1).collect();
            let most = far.iter().max();
            assert!(
                far.len() < 100 && most <= Some(&24),
                "{sigma} with {pixels}: {} are off by up to {most:?}",
                far.len()
            );
        }
    }
}

/// So many squares that cover most of a small picture, each softened by itself.
fn softened(count: usize, sigma: f32) -> Picture {
    let mut random = Random(5);
    let mut items = Items::default();
    for _ in 0..count {
        let mut next = |low, high| random.between(low, high);
        let square = rect(
            [next(0., 40.), next(0., 30.)],
            [next(50., 96.), next(40., 64.)],
        );
        let ink = plain(color(next(0., 1.), next(0., 1.), next(0., 1.), 0.3));
        let open = items.open();
        items.push(Place::HERE, drawing(square, ink));
        items.close(open, Place::HERE, effects(vec![Effect::Blur { sigma }]));
    }
    Picture::of([96, 64], items)
}

/// All images have room, but they take too much together. So the picture is
/// divided, as long as that helps.
#[test]
fn many_images_take_turns() {
    let mut room = Room::of(12_000);
    room.bytes = 2_000_000;
    for (sigma, helps) in [(1.5, true), (60., false)] {
        let picture = softened(80, sigma);
        let one = paint(&mut painter(), &picture, Quality::Draft);
        let mut painter = painter();
        let other = painter.paint_within(&picture, Quality::Draft, "test", room);
        // The textures of the last window are still there.
        assert_eq!(painter.pool.bytes() <= room.bytes, helps);
        for (one, other) in one.iter().zip(bytes(&other.unwrap())) {
            let off = one.iter().zip(other).map(|(a, b)| a.abs_diff(b));
            assert!(off.max() <= Some(1), "{sigma}: {one:?} {other:?}");
        }
    }
}

/// Some lists have to lie in one buffer. If one of them has no room even for a
/// small part of a picture, the picture says so, and does no harm.
#[test]
fn a_picture_can_be_too_crowded() {
    let (device, queue) = device_with(wgpu::Limits {
        max_storage_buffer_binding_size: 1 << 14,
        ..Default::default()
    });
    let mut painter = Painter::new(&device, &queue);
    let red = || plain(color(1., 0., 0., 1.));
    let dots = |count: usize, side: f32| {
        let mut items = Items::default();
        for number in 0..count {
            let [x, y] = [number, number / 30].map(|at| (at % 30) as f32 / 30. * side);
            let dot = rect([x, y], [x + 3., y + 3.]);
            items.push(Place::HERE, drawing(dot, red()));
        }
        Picture::of([side as u32; 2], items)
    };
    let soft = |count: usize| {
        let mut items = Items::default();
        for _ in 0..count {
            let open = items.open();
            items.push(Place::HERE, drawing(rect([10.; 2], [90.; 2]), red()));
            items.close(open, Place::HERE, effects(vec![Effect::Blur { sigma: 9. }]));
        }
        Picture::of([100; 2], items)
    };
    let stripes = |count: usize| {
        let stop = |number| Stop {
            at: number as f32 / count as f32,
            color: color((number % 2) as f32, 0., 0., 1.),
        };
        let ramp = Ramp::Linear {
            from: [0.; 2],
            to: [100., 0.],
        };
        let gradient = Gradient {
            ramp,
            stops: (0..count).map(stop).collect(),
        };
        let mut items = Items::default();
        let ink = Ink {
            fill: Fill::Gradient(gradient),
            blend: Blend::Normal,
        };
        items.push(Place::HERE, drawing(rect([0.; 2], [100.; 2]), vec![ink]));
        Picture::of([100; 2], items)
    };
    let mut says = |picture| {
        let painted = painter.paint(&picture, Quality::Draft, "test");
        painted.err().map(|error| error.to_string())
    };
    let small = [dots(800, 100.), soft(5), stripes(500)];
    assert_eq!(small.map(&mut says), [None, None, None]);
    let too_much = "a picture of 100 x 100 pixels with too much on it".to_owned();
    let much = [dots(3000, 100.), soft(200), stripes(600)];
    assert_eq!(
        much.map(&mut says),
        [(); 3].map(|()| Some(too_much.clone()))
    );
}

/// Each pixel finds its two stops among a thousand, some of which stand at the
/// same place.
#[test]
fn a_gradient_can_have_many_stops() {
    let mut random = Random(11);
    let mut stops: Vec<Stop> = Vec::new();
    for number in 0..1026 {
        let last = stops.last().map_or(0., |stop| stop.at);
        let at = match number {
            0..3 => 0.,
            500..600 => last,
            1020.. => 1.,
            _ if number % 7 == 0 => last,
            _ => random.between(last, (number + 1) as f32 / 1026.),
        };
        let mut next = || random.between(0., 1.);
        let color = color(next(), next(), next(), 0.5 + next() / 2.);
        stops.push(Stop { at, color });
    }
    let gradient = Gradient {
        ramp: Ramp::Linear {
            from: [40., 0.],
            to: [1160., 3.],
        },
        stops,
    };
    let ink = Ink {
        fill: Fill::Gradient(gradient),
        blend: Blend::Normal,
    };
    let mut items = Items::default();
    items.push(Place::HERE, drawing(rect([0.; 2], [1200., 4.]), vec![ink]));
    let picture = Picture::of([1200, 4], items);
    let differs = differs(&mut painter(), &picture, Quality::Draft, 0., 1.5 + coarse());
    assert_eq!(differs, None);
}
