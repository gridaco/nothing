//! A shadow without any blur is as crisp as what casts it, also between two
//! pixels. So it has to look like the same thing painted where it falls.
use super::{
    random::Random,
    space::{dark, lens, turned, view},
    tree::{Thing, Tree, What, items},
    *,
};
use nothing_picture::{Behind, BoxShadow};

const SIZE: [u32; 2] = [92, 70];

fn hard([x, y]: [f32; 2]) -> Shadow {
    Shadow {
        sigma: 0.,
        offset: [x, y],
        color: color(0., 0., 0., 1.),
    }
}

fn casts(offsets: &[[f32; 2]]) -> Group {
    let shadows = offsets.iter().map(|&by| Effect::DropShadow(hard(by)));
    effects(shadows.collect())
}

fn moved([x, y]: [f32; 2]) -> Place {
    Place {
        across: [1., 0., x],
        down: [0., 1., y],
    }
}

fn group(place: Place, about: Group, inside: Vec<Thing>) -> Thing {
    let mask = None;
    Thing {
        place,
        what: What::Group {
            about,
            inside,
            mask,
        },
    }
}

fn one(place: Place, kind: Kind) -> Thing {
    Thing {
        place,
        what: What::One(kind),
    }
}

fn gray(shape: &Shared<Outline>, part: f32) -> Kind {
    drawing(shape.clone(), plain(color(part, part, part, 1.)))
}

fn finished(things: &[Thing]) -> Vec<[u8; 4]> {
    let picture = Picture::of(SIZE, items(things));
    paint(&mut painter(), &picture, Quality::Finished)
}

/// The device rounds corners. So two of 64 samples can look right past an edge
/// in one picture and not in the other.
const TWO_SAMPLES: u8 = 9;

/// Two pictures have to be the same.
fn alike(one: &[Thing], other: &[Thing], name: &dyn std::fmt::Debug) {
    let (one, other) = (finished(one), finished(other));
    for (at, (one, other)) in (0..).zip(one.iter().zip(&other)) {
        let pixel = [at % SIZE[0], at / SIZE[0]];
        let far = (0..4).map(|part| one[part].abs_diff(other[part]));
        assert!(
            far.max().unwrap() <= TWO_SAMPLES,
            "{name:?}: {pixel:?} is {one:?}, not {other:?}"
        );
    }
}

fn shapes() -> [(Shared<Outline>, Place); 3] {
    let shape = rect([5., 5.], [26., 23.]);
    let round = Outline::Ellipse(Bounds {
        min: [6.3, 5.2],
        max: [27.9, 24.1],
    });
    let turned = Place {
        across: [1.1, -0.4, 14.],
        down: [0.4, 1.1, 3.],
    };
    [
        (shape.clone(), Place::HERE),
        (Shared::new(round), Place::HERE),
        (shape, turned),
    ]
}

#[test]
fn a_shadow_that_moves_slowly_stays_crisp() {
    for (shape, place) in shapes() {
        for step in 0..=10 {
            let by = [30. + step as f32 / 10., 17.3];
            let shape = |place, part| one(place, gray(&shape, part));
            alike(
                &[group(place, casts(&[by]), vec![shape(Place::HERE, 1.)])],
                &[group(
                    place,
                    Group::default(),
                    vec![shape(moved(by), 0.), shape(Place::HERE, 1.)],
                )],
                &(step, place),
            );
        }
    }
}

#[test]
fn a_shadow_inside_that_moves_slowly_stays_crisp() {
    for (shape, place) in shapes() {
        for step in 0..=10 {
            let by = [4. + step as f32 / 10., -3.3];
            let about = effects(vec![Effect::InnerShadow(hard(by))]);
            let white = one(Place::HERE, gray(&shape, 1.));
            let shown = finished(&[group(place, about, vec![white])]);
            // What the shadow leaves of it, on black that is cut by the shape.
            let within = Group {
                mask: Some(Mask::Outline {
                    place: Place::HERE,
                    outline: shape.clone(),
                }),
                ..Group::default()
            };
            let left = vec![
                one(Place::HERE, gray(&shape, 0.)),
                one(moved(by), gray(&shape, 1.)),
            ];
            let same = finished(&[group(place, within, left)]);
            for (at, (shown, same)) in (0..).zip(shown.iter().zip(&same)) {
                // Pixels that the shape itself cuts mix three things.
                if same[3] == 255 {
                    let left = stored(f64::from(same[0]) / 255.) * 255.;
                    let pixel = [at % SIZE[0], at / SIZE[0]];
                    let off = (f64::from(shown[0]) - left).abs();
                    // The first samples count for much as light.
                    let least = stored(1. / 64.) * 255. + 1.;
                    assert!(off < least, "{step} {place:?} {pixel:?}: {shown:?} {left}");
                }
            }
        }
    }
}

#[test]
fn shadows_of_shadows_are_crisp_too() {
    let shape = rect([3., 3.], [15., 13.]);
    let shape = |place, part| one(place, gray(&shape, part));
    let [a, b] = [[20.4, 0.7], [1.3, 21.6]];
    let both = [a[0] + b[0], a[1] + b[1]];
    let same: Vec<_> = [a, b, both].map(|by| shape(moved(by), 0.)).into();
    let same = [same, vec![shape(Place::HERE, 1.)]].concat();
    let white = || vec![shape(Place::HERE, 1.)];
    let nested = group(Place::HERE, casts(&[a]), white());
    for things in [
        group(Place::HERE, casts(&[a, b]), white()),
        group(Place::HERE, casts(&[b]), vec![nested]),
    ] {
        alike(&[things], &same, &(a, b));
    }
}

/// Each of them would need a few more images. They fall on quarters of pixels
/// instead.
#[test]
fn many_shadows_in_a_row_stay_crisp_and_keep_their_length() {
    let by = 9.3;
    let shape = rect([2., 4.], [7., 10.]);
    let white = vec![one(Place::HERE, gray(&shape, 1.))];
    let shown = finished(&[group(Place::HERE, casts(&[[by, 0.]; 8]), white)]);
    let row = &shown[6 * SIZE[0] as usize..][..SIZE[0] as usize];
    let much = |from: f32, to: f32| {
        let pixels = row[from as usize..to as usize].iter();
        pixels.map(|pixel| f32::from(pixel[3]) / 255.).sum::<f32>()
    };
    for number in 1..=8 {
        let left = 2. + by * number as f32;
        // Many copies lie here, on quarters that are up to half a pixel apart.
        let all = much(left - 2., left + 7.);
        assert!((4.9..=7.).contains(&all), "{number}: {all}");
        assert!(much(left - 2., left - 1.) == 0. && much(left + 7., left + 8.) == 0.);
    }
    // A soft edge takes more than one pixel on each side.
    let part = row.iter().filter(|pixel| !matches!(pixel[3], 0 | 255));
    assert!(part.count() <= 16, "{row:?}");
}

/// More groups in each other than a painter would have room for, if each of
/// them were painted wherever some shadow falls.
#[test]
fn shadows_of_many_groups_end_somewhere() {
    let shape = rect([1., 1.], [2., 2.]);
    let mut inside = one(Place::HERE, gray(&shape, 1.));
    for number in 0..6 {
        let by = [2.01 * 2_f32.powi(number), 0.13 * number as f32];
        inside = group(Place::HERE, casts(&[by]), vec![inside]);
    }
    let shown = finished(&[inside]);
    let all: f32 = shown.iter().map(|pixel| f32::from(pixel[3]) / 255.).sum();
    // 64 pixels, some of them past the edge.
    assert!((43. ..47.).contains(&all), "{all}");
}

/// Groups with effects, glass and shadows of boxes.
fn soft_things(random: &mut Random) -> Vec<Thing> {
    let shape = |random: &mut Random| {
        let min = random.point(2., 14.);
        let size = random.point(6., 16.);
        rect(min, [min[0] + size[0], min[1] + size[1]])
    };
    let blurred = {
        let sigma = [0.3, 0.8, 1.5, 4., 9.][random.below(5)];
        let shape = one(Place::HERE, gray(&shape(random), 0.5));
        group(
            moved(random.point(-3., 3.)),
            effects(vec![Effect::Blur { sigma }]),
            vec![shape],
        )
    };
    let shaded = {
        let mut shadow = |inner: bool| {
            let shadow = Shadow {
                sigma: [0., 0.4, 2.][random.below(3)],
                ..hard(random.point(-4., 4.))
            };
            if inner {
                Effect::InnerShadow(shadow)
            } else {
                Effect::DropShadow(shadow)
            }
        };
        let list = vec![shadow(false), shadow(true), shadow(false)];
        let shape = one(Place::HERE, gray(&shape(random), 1.));
        group(moved(random.point(-3., 3.)), effects(list), vec![shape])
    };
    let glass = Group {
        behind: Some(Behind {
            sigma: random.between(1.2, 5.),
            within: random.chance(2).then(|| shape(random)),
        }),
        opacity: random.between(0.5, 1.),
        ..Group::default()
    };
    let box_shadow = Kind::BoxShadow(BoxShadow {
        edge: shape(random),
        caster: Some((*shape(random)).clone()),
        shadow: Shadow {
            sigma: [0., 0.4, 3.][random.below(3)],
            ..hard(random.point(-4., 4.))
        },
        inset: random.chance(2),
    });
    vec![
        blurred,
        shaded,
        one(Place::HERE, box_shadow),
        group(Place::HERE, glass, Vec::new()),
    ]
}

/// Where a pile of things casts its shadow, it has to cover as much as if it
/// were painted there. Says which pixel is farthest from that.
fn casts_itself(painter: &mut Painter, pile: &[Thing], by: [f32; 2], most: u8) -> Option<String> {
    let size = [140, 80];
    let cut = Group {
        mask: Some(Mask::Outline {
            place: Place::HERE,
            outline: rect([0., 0.], [40., 40.]),
        }),
        ..Group::default()
    };
    // Glass ends in other pixels where the edge of the picture is near.
    let pile = group(moved([20., 20.]), cut, pile.to_vec());
    let mut finished = |thing| {
        let picture = Picture::of(size, items(&[thing]));
        paint(painter, &picture, Quality::Finished)
    };
    let shown = finished(group(Place::HERE, casts(&[by]), vec![pile.clone()]));
    let same = finished(group(moved(by), Group::default(), vec![pile]));
    let pixels = (0..).zip(shown.iter().zip(&same));
    let off = pixels
        .filter(|(at, _)| at % size[0] >= 60)
        .map(|(at, pair)| {
            let [shown, same] = [pair.0[3], pair.1[3]];
            let pixel = [at % size[0], at / size[0]];
            (shown.abs_diff(same), pixel, shown, same)
        });
    let (off, pixel, shown, same) = off.max_by_key(|pixel| pixel.0)?;
    (off > most).then(|| format!("{pixel:?} covers {shown}, not {same}"))
}

#[test]
fn everything_casts_a_crisp_shadow() {
    let mut painter = painter();
    let mut wrong = |tree: &Tree, by| casts_itself(&mut painter, &tree.inside, by, TWO_SAMPLES);
    for seed in 5000..5060 {
        let mut random = Random(seed);
        let mut tree = random.picture(seed % 2 == 0);
        if seed % 3 > 0 {
            tree.inside.extend(soft_things(&mut random));
        }
        let by = [40. + random.between(0., 6.), random.between(0., 6.)];
        if wrong(&tree, by).is_some() {
            let tree = tree.smallest(|tree| wrong(tree, by).is_some());
            panic!("seed {seed}, {by:?}: {:?} in {tree:#?}", wrong(&tree, by));
        }
    }
}

/// The image of a plane lies on other pixels when the picture is moved. So the
/// edges of planes change a little more.
#[test]
fn planes_in_space_cast_a_crisp_shadow() {
    let pose = turned([-10., 2., 0.], 40., 15.);
    let mut view = view(lens(), vec![(pose, dark())]);
    view.background = None;
    let scene = Kind::Scene(Shared::new(view.picture().scene));
    let mut painter = painter();
    for step in 0..=10 {
        let by = [44. + step as f32 / 10., 3.7];
        let off = casts_itself(&mut painter, &[one(Place::HERE, scene.clone())], by, 24);
        assert!(off.is_none(), "{by:?}: {off:?}");
    }
}
