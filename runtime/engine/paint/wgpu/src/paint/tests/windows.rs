//! A picture that is too large for one sheet is painted in windows. Nobody can
//! see where they meet.
use super::{random::Random, *};
use nothing_picture::{Behind, Mark, Overlap, Tone};

const SIZE: [u32; 2] = [360, 260];

fn dot(x: f32, y: f32, radius: f32) -> Shared<Outline> {
    Shared::new(Outline::Ellipse(Bounds {
        min: [x - radius, y - radius],
        max: [x + radius, y + radius],
    }))
}

/// Everything that looks farther than one pixel.
fn picture(seed: u64) -> Picture {
    let mut items = Items::default();
    // Something in every part of the picture.
    for number in 0..24 {
        let tree = Random(seed * 100 + number).picture(true);
        let [x, y] = [number % 6, number / 6].map(|at| at as f32);
        let place = Place {
            across: [1.9, 0.1, x * 60. - 4.],
            down: [-0.1, 2.1, y * 62.],
        };
        items.push(place, Kind::Scene(Shared::new(tree.scene())));
    }
    let shadow = |sigma, offset| Shadow {
        sigma,
        offset,
        color: color(0.1, 0.2, 0.6, 0.8),
    };
    let ink = || plain(color(0.9, 0.5, 0.1, 0.8));

    let open = items.open();
    items.push(Place::HERE, drawing(dot(90., 60., 30.), ink()));
    items.push(Place::HERE, drawing(rect([20., 20.], [60., 32.]), ink()));
    let turned = Place {
        across: [0.9, -0.3, 15.],
        down: [0.3, 0.9, -10.],
    };
    let falls = vec![
        Effect::DropShadow(shadow(4., [7., 5.])),
        Effect::InnerShadow(shadow(2., [-3., 1.])),
    ];
    items.close(open, turned, effects(falls));

    // Wide enough to be halved a few times.
    let open = items.open();
    items.push(Place::HERE, drawing(rect([40., 70.], [120., 110.]), ink()));
    items.close(
        open,
        Place::HERE,
        effects(vec![Effect::Blur { sigma: 21. }]),
    );

    // Glass over all of it.
    let open = items.open();
    let about = Group {
        behind: Some(Behind {
            sigma: 6.,
            within: Some(dot(100., 65., 47.3)),
        }),
        ..Group::default()
    };
    items.close(open, Place::HERE, about);

    let bytes = (0..64 * 64).map(|at| (at * 37 + at / 64 * 11) as u8);
    let grain = Pixels::new([64; 2], Format::Coverage, Arc::new(bytes.collect())).unwrap();
    let copies = (0..5).map(|copy| Place {
        across: [0.6, 0.2, copy as f32 * 30.3],
        down: [-0.2, 0.5, 80.7],
    });
    let mark = Mark {
        footprint: rect([-50., 0.], [350., 230.]),
        pixel: 1.,
        tone: Tone::Scattered {
            artwork: grain,
            copies: Shared::new(copies.collect()),
            overlap: Overlap::Accumulate,
        },
    };
    let shape = Shape::Mark(mark);
    let inks = ink();
    items.push(Place::HERE, Kind::Drawing(Drawing { shape, inks }));

    // A frame of a video that shrinks.
    let bytes = (0..90 * 90 * 4).map(|at| (at * 29 + at / 360 * 5) as u8);
    let frame = Pixels::new(
        [90; 2],
        Format::Color(Alpha::Opaque),
        Arc::new(bytes.collect()),
    );
    let small = Place {
        across: [0.41, 0., 70.2],
        down: [0., 0.37, 3.7],
    };
    items.push(small, Kind::Footage(frame.unwrap()));
    Picture::of(SIZE, items)
}

#[test]
fn windows_fit_together() {
    let mut painter = painter();
    let whole = u64::from(SIZE[0] * SIZE[1]);
    for seed in 0..3 {
        let picture = picture(seed);
        let one = paint(&mut painter, &picture, Quality::Draft);
        for parts in [2, 5] {
            let other = painter.paint_within(&picture, Quality::Draft, whole / parts);
            let other = bytes(&other.unwrap());
            let off = one.iter().zip(&other).map(|(one, other)| {
                let parts = one.iter().zip(other).map(|(a, b)| a.abs_diff(*b));
                parts.max().unwrap_or(0)
            });
            // Corners are rounded a little differently on another sheet, so one
            // or two of the 32 points in a pixel can lie on the other side of
            // an edge.
            let far: Vec<_> = off.filter(|&off| off > 1).collect();
            let most = far.iter().max();
            assert!(
                far.len() < 50 && most <= Some(&16),
                "{seed} in {parts}: {} are off by up to {most:?}",
                far.len()
            );
        }
    }
}

/// Something that takes too much room even for a small part of a picture says
/// so, and does no harm.
#[test]
fn a_blur_can_reach_too_far() {
    let blurred = |sigma| {
        let mut items = Items::default();
        let open = items.open();
        let everywhere = rect([-1e6; 2], [1e6; 2]);
        items.push(
            Place::HERE,
            drawing(everywhere, plain(color(1., 0., 0., 1.))),
        );
        items.close(open, Place::HERE, effects(vec![Effect::Blur { sigma }]));
        Picture::of([300, 200], items)
    };
    let mut painter = painter();
    let error = painter.paint(&blurred(4000.), Quality::Draft).unwrap_err();
    assert_eq!(
        error.to_string(),
        "a picture of 300 x 200 pixels with too much on it"
    );
    let painted = paint(&mut painter, &blurred(100.), Quality::Draft);
    assert!(painted.iter().all(|pixel| *pixel == [255, 0, 0, 255]));
}
