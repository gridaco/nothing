//! Pixels that no line splits are painted once, the others many times.
use super::{
    random::Random,
    tree::{Thing, Tree, What},
    *,
};

const SIZE: [u32; 2] = [36, 28];

/// Triangles that nobody can see, with a line in every pixel. Under them, all
/// samples are painted.
fn net() -> Thing {
    let [across, down] = SIZE.map(|side| side as usize + 1);
    let rest = (0..across * down).map(|at| [at % across, at / across].map(|at| at as f64));
    let rest: Vec<_> = rest.collect();
    let mut triangles = Vec::new();
    for at in 0..across * (down - 1) {
        if at % across + 1 < across {
            triangles.push([at, at + 1, at + across]);
            triangles.push([at + 1, at + across + 1, at + across]);
        }
    }
    let clear = Pixels::new(
        [1; 2],
        Format::Color(Alpha::Premultiplied),
        Arc::new(vec![0; 4]),
    );
    let grid = Shared::new(Grid::new(rest.clone(), triangles).unwrap());
    let bent = Bent {
        image: clear.unwrap(),
        mesh: Mesh::new(grid, rest).unwrap(),
    };
    Thing {
        place: Place::HERE,
        what: What::One(Kind::Bent(bent)),
    }
}

/// The picture with a net and without one.
fn both(painter: &mut Painter, things: Vec<Thing>, quality: Quality) -> [Vec<[u8; 4]>; 2] {
    [Vec::new(), vec![net()]].map(|net| {
        let tree = Tree {
            extent: SIZE.map(f64::from),
            background: None,
            view: Place::HERE,
            inside: [&things[..], &net].concat(),
        };
        paint(painter, &tree.picture(), quality)
    })
}

#[test]
fn what_is_left_out_would_show_nothing() {
    let mut painter = painter();
    for seed in 3000..3060 {
        let tree = Random(seed).picture(seed % 2 == 0);
        let scene = Thing {
            place: Place::HERE,
            what: What::Scene(tree),
        };
        let [without, with] = both(&mut painter, vec![scene], Quality::Finished);
        assert!(without == with, "{seed}");
    }
}

/// Numbers are rounded there, so a shape doesn't end exactly at its lines.
#[test]
fn shapes_far_from_zero_are_split_where_they_end() {
    let mut painter = painter();
    let mut random = Random(5);
    let far = [9e6, -9e6];
    for _ in 0..40 {
        let point = |random: &mut Random| {
            let [x, y] = random.point(0., 28.);
            [far[0] + x, far[1] + y]
        };
        let points: Vec<_> = (0..7).map(|_| point(&mut random)).collect();
        let mut verbs = vec![Verb::Line; 7];
        verbs[0] = Verb::Move;
        verbs.push(Verb::Close);
        let trace = Trace::new(verbs, points, Vec::new(), Rule::EvenOdd).unwrap();
        let outline = Shared::new(Outline::Trace(trace));
        let shape = Thing {
            place: Place {
                across: [1., 0., -far[0]],
                down: [0., 1., -far[1]],
            },
            what: What::One(drawing(outline, plain(color(1., 1., 1., 1.)))),
        };
        let [without, with] = both(&mut painter, vec![shape], Quality::Finished);
        assert!(without == with);
    }
}

/// A shape with so many corners is cut into bands that are thinner than the
/// device can tell. Some of them turn over and lie on others.
#[test]
fn a_see_through_shape_shows_once() {
    let count = 6000;
    let side = |x: f32, from: usize| {
        let points = (0..count).map(move |number| {
            let off = (number * 7919 % 13) as f32 / 40.;
            let along = (2 * number + from) as f32 / (2 * count) as f32;
            [x + off, along * 60. - 30.]
        });
        points.collect::<Vec<_>>()
    };
    let mut points = side(-20., 0);
    points.extend(side(20., 1).into_iter().rev());
    let mut verbs = vec![Verb::Line; points.len()];
    verbs[0] = Verb::Move;
    verbs.push(Verb::Close);
    let trace = Trace::new(verbs, points, Vec::new(), Rule::NonZero).unwrap();
    let outline = Shared::new(Outline::Trace(trace));
    for angle in [0.2_f32, 0.7, 1.4] {
        let (sine, cosine) = angle.sin_cos();
        let place = Place {
            across: [cosine, -sine, 40.],
            down: [sine, cosine, 40.],
        };
        let mut items = Items::default();
        let ink = plain(color(1., 1., 1., 0.4));
        items.push(place, drawing(outline.clone(), ink));
        let picture = Picture::of([80; 2], items);
        let painted = paint(&mut painter(), &picture, Quality::Finished);
        for (at, pixel) in (0..).zip(&painted) {
            let [x, y] = [at % 80, at / 80].map(|at: u32| at as f32 - 39.5);
            let there = [x * cosine + y * sine, y * cosine - x * sine];
            if there[0].abs() < 18. && there[1].abs() < 28. {
                assert_eq!(*pixel, [102; 4], "{angle}: {there:?}");
            }
        }
    }
}
