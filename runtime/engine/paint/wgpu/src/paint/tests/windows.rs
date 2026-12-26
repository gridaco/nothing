//! A picture that is too large for one sheet is painted in windows. Nobody can
//! see where they meet.
use super::{
    random::Random,
    soft::below,
    space::{self, crossing, view},
    *,
};
use nothing_picture::{Behind, Mark, Overlap, Tone};

const SIZE: [u32; 2] = [360, 260];

/// How far a few pixels may be off where windows meet, of 255. Corners are
/// rounded a little differently on another sheet, so a few of the 32 points in
/// a pixel can lie on the other side of an edge, or one of four where the copies
/// of a brush end. The image of a plane depends on how much of it is seen.
pub(super) const CORNERS: u8 = 24;

fn dot(x: f64, y: f64, radius: f64) -> Shared<Outline> {
    Shared::new(Outline::Ellipse(Bounds {
        min: [x - radius, y - radius],
        max: [x + radius, y + radius],
    }))
}

/// Everything that looks farther than one pixel.
pub(super) fn picture(seed: u64) -> Picture {
    let mut items = Items::default();
    // Something in every part of the picture.
    for number in 0..24 {
        let tree = Random(seed * 100 + number).picture(true);
        let [x, y] = [number % 6, number / 6].map(|at| at as f64);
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
        across: [0.6, 0.2, f64::from(copy) * 30.3],
        down: [-0.2, 0.5, 80.7],
    });
    let mark = Mark {
        footprint: rect([-50., 0.], [350., 230.]),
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

    // Planes that cross, and shadows without any blur between two pixels.
    let mut view = view(space::open(4.), crossing());
    view.background = None;
    let open = items.open();
    let space = Kind::Scene(Shared::new(view.picture().scene));
    let place = Place {
        across: [0.9, 0., 200.3],
        down: [0., 0.9, 150.6],
    };
    items.push(place, space);
    let hard = [[21.4, 9.7], [-13.2, 11.9]].map(|by| Effect::DropShadow(shadow(0., by)));
    items.close(open, Place::HERE, effects(hard.into()));

    // More masks than one image can count.
    let groups: Vec<_> = (0..300).map(|_| items.open()).collect();
    items.push(Place::HERE, drawing(rect([200., 0.], [360., 90.]), ink()));
    for (number, open) in groups.into_iter().enumerate().rev() {
        let outline = dot(
            280. + (number as f64).sin(),
            45. + (number as f64).cos(),
            44.,
        );
        let place = Place::HERE;
        let about = Group {
            mask: Some(Mask::Outline { place, outline }),
            ..Group::default()
        };
        items.close(open, Place::HERE, about);
    }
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
            let other = squeezed(&mut painter, &picture, Quality::Draft, whole / parts);
            let other = bytes(&other.unwrap());
            let off = one.iter().zip(&other).map(|(one, other)| {
                let parts = one.iter().zip(other).map(|(a, b)| a.abs_diff(*b));
                parts.max().unwrap_or(0)
            });
            let far: Vec<_> = off.filter(|&off| off > 1).collect();
            let most = far.iter().max();
            assert!(
                far.len() < 100 && most <= Some(&CORNERS),
                "{seed} in {parts}: {} are off by up to {most:?}",
                far.len()
            );
        }
    }
}

/// Something that takes too much room even for a small part of a picture says
/// so, and does no harm.
#[test]
fn a_picture_can_be_too_much() {
    // Each of these reads farther out than the one around it.
    let blurred = |sigma, times| {
        let mut items = Items::default();
        let groups: Vec<_> = (0..times).map(|_| items.open()).collect();
        let everywhere = rect([-1e6; 2], [1e6; 2]);
        let red = plain(color(1., 0., 0., 1.));
        items.push(Place::HERE, drawing(everywhere, red));
        for open in groups.into_iter().rev() {
            let blur = effects(vec![Effect::Blur { sigma }]);
            items.close(open, Place::HERE, blur);
        }
        Picture::of([300, 200], items)
    };
    let mut painter = painter();
    let mut paint = |sigma, times| {
        let painted = squeezed(
            &mut painter,
            &blurred(sigma, times),
            Quality::Draft,
            200_000,
        );
        painted.map(|texture| bytes(&texture))
    };
    let error = paint(1e9, 200).unwrap_err().to_string();
    assert_eq!(error, "a picture of 300 x 200 pixels with too much on it");
    // Even if every pixel of it would show, it is painted smaller before that.
    for times in [4, 40] {
        let painted = paint(7., times).unwrap();
        assert!(painted.iter().all(|pixel| *pixel == [255, 0, 0, 255]));
    }
}

/// What a very wide blur reads is painted smaller, so there is room for it.
#[test]
fn a_blur_can_reach_far() {
    for sigma in [400., 4000.] {
        let mut items = Items::default();
        let open = items.open();
        let left = rect([-1e6; 2], [150., 1e6]);
        items.push(Place::HERE, drawing(left, plain(color(1., 0., 0., 1.))));
        items.close(open, Place::HERE, effects(vec![Effect::Blur { sigma }]));
        let picture = Picture::of([300, 200], items);
        let texture = squeezed(&mut painter(), &picture, Quality::Draft, 1_000_000);
        let painted = bytes(&texture.unwrap());
        // Half of the light falls on each side of the edge, where it was.
        let row = &painted[300 * 100..][..300];
        let alpha = |x: usize| f64::from(row[x][3]) / 255.;
        assert!((alpha(149) + alpha(150) - 1.).abs() < 0.015, "{sigma}");
        assert!(
            row.windows(2).all(|pair| pair[0][3] >= pair[1][3]),
            "{sigma}"
        );
        let beside = |x: f64| below((150. - x) / f64::from(sigma));
        for x in [0, 60, 110, 190, 240, 299] {
            let off = alpha(x) - beside(x as f64 + 0.5);
            assert!(off.abs() < 0.012, "{sigma} is off by {off} at {x}");
        }
    }
}

/// Each of many blurs reads farther out than the one after it. Together they
/// look like a single one.
#[test]
fn many_wide_blurs_can_follow_each_other() {
    let blurred = |sigma, times| {
        let mut items = Items::default();
        let open = items.open();
        let red = plain(color(1., 0., 0., 1.));
        items.push(Place::HERE, drawing(rect([-150., 60.], [130., 900.]), red));
        items.close(
            open,
            Place::HERE,
            effects(vec![Effect::Blur { sigma }; times]),
        );
        Picture::of([300, 200], items)
    };
    let mut painter = painter();
    let one = paint(
        &mut painter,
        &blurred(100. * 6_f32.sqrt(), 1),
        Quality::Draft,
    );
    for room in [8_650_000, 1_000_000] {
        let many = squeezed(&mut painter, &blurred(100., 6), Quality::Draft, room);
        let many = bytes(&many.unwrap());
        let parts = one.iter().flatten().zip(many.iter().flatten());
        let off = parts.map(|(a, b)| a.abs_diff(*b)).max();
        assert!(off <= Some(2), "{off:?}");
    }
}

/// A shadow can fall into the picture from something far outside of it, and
/// throw a shadow itself.
#[test]
fn a_shadow_can_fall_far() {
    let falls = |sigma, offset| {
        Effect::DropShadow(Shadow {
            sigma,
            offset,
            color: color(0.1, 0.4, 0.9, 0.8),
        })
    };
    let mut painter = painter();
    let mut paint = |by: f32| {
        let mut items = Items::default();
        let open = items.open();
        let red = plain(color(1., 0., 0., 1.));
        let left = 100. - by;
        items.push(
            Place::HERE,
            drawing(rect([left, 80.5], [left + 60.25, 120.]), red),
        );
        let falls = vec![falls(3., [by, 4.]), falls(5., [-9., by - 100.])];
        items.close(open, Place::HERE, effects(falls));
        let picture = Picture::of([300, 200], items);
        let texture = squeezed(&mut painter, &picture, Quality::Finished, 1_000_000);
        bytes(&texture.unwrap())
    };
    let first = paint(1000.);
    assert_eq!(first[300 * 100 + 130], [20, 82, 184, 204]);
    for by in [9000., 50_000.] {
        // Numbers can be rounded differently somewhere else on a texture.
        let other = paint(by);
        let parts = first.iter().flatten().zip(other.iter().flatten());
        assert!(parts.into_iter().all(|(a, b)| a.abs_diff(*b) <= 1));
    }
}

/// The same for glass that looks at a scene which is much larger than the
/// picture. One edge of the scene is near, and its outermost color goes on.
#[test]
fn glass_can_look_far() {
    let sigma = 400.;
    let mut items = Items::default();
    let red = plain(color(1., 0., 0., 1.));
    let blue = plain(color(0., 0., 1., 1.));
    items.push(Place::HERE, drawing(rect([0.; 2], [9650., 2e4]), red));
    items.push(Place::HERE, drawing(rect([9990., 0.], [1e4, 2e4]), blue));
    let open = items.open();
    let within = None;
    let about = Group {
        behind: Some(Behind { sigma, within }),
        ..Group::default()
    };
    items.close(open, Place::HERE, about);
    let scene = Picture::of([10_000, 20_000], items).scene;
    let mut all = Items::default();
    let place = Place {
        across: [1., 0., -9500.],
        down: [0., 1., -1e4],
    };
    all.push(place, Kind::Scene(Shared::new(scene)));
    let picture = Picture::of([300, 200], all);
    let texture = squeezed(&mut painter(), &picture, Quality::Draft, 1_000_000);
    let row = &bytes(&texture.unwrap())[300 * 100..][..300];
    for x in [0, 60, 149, 220, 299] {
        let left_of = |edge: f64| below((edge - x as f64 - 0.5) / f64::from(sigma));
        let (red, blue) = (left_of(150.), 1. - left_of(490.));
        let expected = change([red, 0., blue, red + blue], stored);
        for part in 0..4 {
            let off = f64::from(row[x][part]) - expected[part] * 255.;
            assert!(off.abs() < 1.5, "{x}: {:?} instead of {expected:?}", row[x]);
        }
    }
}
