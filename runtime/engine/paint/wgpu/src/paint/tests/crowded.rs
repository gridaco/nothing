//! Pictures with very much on them.
use super::{
    marks::artwork,
    random::Random,
    space::{View, open, turned, view},
    *,
};
use crate::{cut::Cut, fill::Corner, paint::jobs::TooMuch};
use nothing_picture::{Mark, Overlap, Pose, Tone};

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
                across: [cos, -sin, next() * width].map(f64::from),
                down: [sin, cos, next() * height].map(f64::from),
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

/// How many corners all of their triangles have.
fn corners(count: usize) -> usize {
    Cut::new(&leaf(), 1. / 64., None).triangles.len() * 3 * 3 * count
}

/// What one buffer has no room for lies in several: the corners, the lines that
/// split pixels, and the artwork of brushes.
#[test]
fn no_buffer_has_to_hold_everything() {
    let mut items = Items::default();
    let leaves = leaves(800, 4.);
    let size = leaves.size;
    items.push(Place::HERE, Kind::Scene(Shared::new(leaves.scene)));
    let copies = (0..8000).map(|copy| Place {
        across: [0.5, 0.1, f64::from(copy % 97) * 3.],
        down: [-0.1, 0.5, f64::from(copy % 83) * 2.3],
    });
    let mark = Mark {
        footprint: rect([0.; 2], [300., 200.]),
        tone: Tone::Scattered {
            artwork: artwork([9, 7]),
            copies: Shared::new(copies.collect()),
            overlap: Overlap::Strongest,
        },
    };
    let shape = Shape::Mark(mark);
    let inks = plain(color(0.9, 0.3, 0.1, 0.8));
    items.push(Place::HERE, Kind::Drawing(Drawing { shape, inks }));
    let picture = Picture::of(size, items);
    let one = paint(&mut painter(), &picture, Quality::Draft);
    let most = corners(800) / 10;
    let small = device_with(wgpu::Limits {
        // Some devices have an odd limit.
        max_buffer_size: (most * size_of::<Corner>()) as u64 + 3,
        ..Default::default()
    });
    let mut painter = painter_on(&small);
    let other = painted(&mut painter, &picture, Quality::Draft).unwrap();
    assert!(bytes_on(&small, &other) == one);
}

/// What is too much about a picture that is painted in one window, if anything
/// is.
fn too_much(picture: &Picture, room: Room) -> Option<TooMuch> {
    let mut painter = painter();
    let painted = painted(&mut painter, picture, Quality::Draft).unwrap();
    let to = Destination {
        name: "test",
        view: painted.create_view(&Default::default()),
    };
    let subject = Subject::Picture(picture);
    let all = subject.block();
    let mut job = Job::new(subject, all, room);
    let whole = Window::first(all);
    match painter.window(&mut job, whole, (Quality::Draft, 0), &to) {
        Err(Unpainted::Full(full)) => Some(full.much),
        Err(Unpainted::Without(_)) => panic!("there is no look in it"),
        Err(Unpainted::Wrong(error)) => panic!("{error}"),
        Ok(()) => None,
    }
}

/// A blur reads a taller image than this strip. Its triangles do not
/// count towards the window, but the crisp fill still has a span limit.
#[test]
fn a_crisp_blur_source_keeps_rows_beyond_the_window() {
    let mut items = Items::default();
    let open = items.open();
    let mut pen = nothing_picture::Pen::default();
    pen.polygon([[-10., -20.], [550., -20.], [550., 30.], [-10., 30.]]);
    let shape = Shape::Crisp(Outline::Trace(pen.finish(Rule::NonZero)).into());
    let inks = plain(color(1., 0., 0., 1.));
    items.push(Place::HERE, Kind::Drawing(Drawing { shape, inks }));
    items.close(open, Place::HERE, effects(vec![Effect::Blur { sigma: 4. }]));
    let picture = Picture::of([512, 10], items);
    let mut room = Room::of(1024 * 1024);
    room.corners = 60;
    let quality = Quality::Draft;
    let mut painter = painter();
    let reference = paint(&mut painter, &picture, quality);
    let limited = bytes(&within(&mut painter, &picture, quality, room).unwrap());
    assert_eq!(apart(&reference, &limited), (0, 0));
}

/// A window that shows too much is divided, even if all images have room.
#[test]
fn a_window_can_be_too_crowded() {
    let tried = |count: usize| too_much(&leaves(count, 1.5), Room::of(120_000));
    assert_eq!([20, 800].map(tried), [None, Some(TooMuch::Things)]);
}

/// Whatever is too much for one window: the next one gets its textures when the
/// device has none of the last one any more.
#[test]
fn windows_take_turns_with_their_textures() {
    let mut small = Room::of(12_000);
    small.bytes = 2_000_000;
    let pixels = (softened(40, 1.5), Room::of(3_000));
    let things = (leaves(800, 1.5), Room::of(120_000));
    let bytes = (softened(80, 1.5), small);
    let much = [&pixels, &things, &bytes].map(|(picture, room)| too_much(picture, *room));
    assert!(
        matches!(
            much,
            [
                Some(TooMuch::Pixels(_)),
                Some(TooMuch::Things),
                Some(TooMuch::Bytes(_))
            ]
        ),
        "{much:?}"
    );
    for (picture, room) in [pixels, things, bytes] {
        let mut painter = painter();
        within(&mut painter, &picture, Quality::Draft, room).unwrap();
        let load = &painter.pool.load;
        assert!(load.most < load.all / 3, "{} of {}", load.most, load.all);
    }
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
        let other = within(&mut painter, &picture, Quality::Draft, room);
        // The textures of the last window are still there.
        assert_eq!(painter.pool.bytes() <= room.bytes, helps);
        let (count, most) = apart(&one, &bytes(&other.unwrap()));
        // There, many of the 80 that lie on each other are a bit off.
        assert!(
            f64::from(most) <= 1. + 2. * coarse_on_windows(),
            "{sigma}: {count} are off by up to {most}"
        );
    }
}

/// Wide blurs in each other read as much for half a picture as for all of it, so
/// a half isn't divided again. But each is only there for the next one. The
/// device lets go of it in between, and that changes nothing.
#[test]
fn what_nobody_reads_any_more_makes_room() {
    let mut items = Items::default();
    let open: Vec<_> = (0..40).map(|_| items.open()).collect();
    items.push(
        Place::HERE,
        drawing(
            rect([20., 10.], [70., 50.]),
            plain(color(0.9, 0.4, 0.1, 1.)),
        ),
    );
    for open in open.into_iter().rev() {
        let sigma = 4.;
        items.close(open, Place::HERE, effects(vec![Effect::Blur { sigma }]));
    }
    let picture = Picture::of([96, 64], items);
    let mut plenty = painter();
    let one = paint(&mut plenty, &picture, Quality::Draft);
    let mut room = Room::of(ROOM);
    room.bytes = plenty.pool.load.most / 4;
    let mut painter = painter();
    let other = within(&mut painter, &picture, Quality::Draft, room);
    for (one, other) in one.iter().zip(bytes(&other.unwrap())) {
        let off = one.iter().zip(other).map(|(a, b)| a.abs_diff(b)).max();
        assert!(off.map(f64::from) <= Some(coarse()), "{one:?} {other:?}");
    }
    let most = painter.pool.load.most;
    assert!(most <= room.bytes, "{most} of {}", room.bytes);
}

/// So many see-through planes with fine stripes. Each covers the picture, and
/// they lean to a side by so many degrees.
fn panes(count: usize, radius: f64, lean: f64) -> Picture {
    let mut random = Random(9);
    let planes = (0..count).map(|number| {
        let mut next = |low, high| random.between(low, high);
        let mut items = Items::default();
        for stripe in 0..60 {
            let at = stripe as f32 * 4.;
            let ink = plain(color(next(0., 1.), next(0., 1.), next(0., 1.), 0.1));
            items.push(Place::HERE, drawing(rect([at, 0.], [at + 2., 160.]), ink));
        }
        let ahead = number as f64 / count as f64 * 120.;
        let lean = if number % 2 == 0 { lean } else { -lean };
        (turned([-72., -48., ahead - 60.], lean, 0.), items)
    });
    view(open(radius), planes.collect()).picture()
}

/// If each plane covers all of a picture, then not even a small window has room
/// for the whole of many. There are as many windows as it takes.
#[test]
fn no_number_of_planes_is_too_much() {
    let mut room = Room::of(120_000);
    room.bytes = 12_000_000;
    for radius in [0., 6.] {
        for lean in [0., 25.] {
            let picture = panes(100, radius, lean);
            let one = paint(&mut painter(), &picture, Quality::Draft);
            let mut painter = painter();
            let other = within(&mut painter, &picture, Quality::Draft, room);
            // How far each box of 16 x 16 pixels is off. Leaning stripes fall on
            // other pixels in each window.
            let mut boxes = [[0.; 4]; 24];
            for (at, (one, other)) in one.iter().zip(bytes(&other.unwrap())).enumerate() {
                let sums = &mut boxes[at / 96 / 16 * 6 + at % 96 / 16];
                for (part, sum) in sums.iter_mut().enumerate() {
                    *sum += f64::from(other[part]) - f64::from(one[part]);
                }
            }
            let off = boxes.as_flattened().iter().map(|sum| sum.abs() / 256.);
            let off = off.fold(0., f64::max);
            let most = painter.pool.load.most;
            assert!(
                off < 1.5 && most <= room.bytes,
                "{radius} {lean}: {off} {most}"
            );
        }
    }
}

/// Some lists have to lie in one buffer. If one of them has no room even for a
/// small part of a picture, the picture says so, and does no harm.
#[test]
fn a_picture_can_be_too_crowded() {
    let mut painter = painter_on(&device_with(wgpu::Limits {
        max_storage_buffer_binding_size: 1 << 14,
        ..Default::default()
    }));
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
        let gradient = Gradient::new(ramp, (0..count).map(stop).collect()).unwrap();
        let mut items = Items::default();
        let ink = Ink {
            fill: Fill::Gradient(gradient),
            blend: Blend::Normal,
        };
        items.push(Place::HERE, drawing(rect([0.; 2], [100.; 2]), vec![ink]));
        Picture::of([100; 2], items)
    };
    let nested = |count: usize| {
        let mut items = Items::default();
        let groups: Vec<_> = (0..count).map(|_| items.open()).collect();
        items.push(Place::HERE, drawing(rect([10.; 2], [90.; 2]), red()));
        for open in groups.into_iter().rev() {
            items.close(open, Place::HERE, effects(vec![Effect::Blur { sigma: 1. }]));
        }
        Picture::of([100; 2], items)
    };
    let lenses = |count: usize| {
        let mut plane = Items::default();
        plane.push(Place::HERE, drawing(rect([10.; 2], [90.; 2]), red()));
        let view = View {
            size: [100; 2],
            extent: [100.; 2],
            ..view(open(20.), vec![(Pose::at([0.; 3]), plane)])
        };
        let mut items = Items::default();
        let scene = Shared::new(view.picture().scene);
        for _ in 0..count {
            items.push(Place::HERE, Kind::Scene(scene.clone()));
        }
        Picture::of([100; 2], items)
    };
    let mut says = |picture| {
        let painted = painted(&mut painter, &picture, Quality::Finished);
        painted.err().map(|error| error.to_string())
    };
    // Coats, works, the stops of gradients, turns, and the rays of lenses.
    let some = [dots(800, 100.), soft(5), stripes(500), nested(8), lenses(3)];
    assert_eq!(some.map(&mut says), [const { None }; 5]);
    let too_much = "a picture of 100 x 100 pixels with too much on it".to_owned();
    let many = [
        dots(3000, 100.),
        soft(200),
        stripes(600),
        nested(20),
        lenses(20),
    ];
    assert_eq!(
        many.map(&mut says),
        [(); 5].map(|()| Some(too_much.clone()))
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
    let gradient = Gradient::new(
        Ramp::Linear {
            from: [40., 0.],
            to: [1160., 3.],
        },
        stops,
    )
    .unwrap();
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
