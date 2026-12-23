//! What glass sees past the edges of its scene. A white shape ends left of the
//! picture there, and glass lies over it.
use super::{
    soft::below,
    space::{lens, view},
    tree::{Thing, Tree, What, items},
    *,
};
use nothing_picture::{Behind, Pose};

const SIZE: [u32; 2] = [64, 12];
const SIGMA: f32 = 5.;

fn group(about: Group, inside: Vec<Thing>) -> Thing {
    let mask = None;
    Thing {
        place: Place::HERE,
        what: What::Group {
            about,
            inside,
            mask,
        },
    }
}

fn falls(by: f32) -> Group {
    effects(vec![Effect::DropShadow(Shadow {
        sigma: 0.,
        offset: [by, 0.],
        color: color(0., 0., 0., 1.),
    })])
}

fn blur(sigma: f32) -> Group {
    effects(vec![Effect::Blur { sigma }])
}

/// A shape that ends at `end`, and glass.
fn seen(end: f32, glass: Option<Merged>) -> Vec<Thing> {
    let shape = drawing(
        rect([-900., -900.], [end, 900.]),
        plain(color(1., 1., 1., 1.)),
    );
    let shape = Thing {
        place: Place::HERE,
        what: What::One(shape),
    };
    let about = Group {
        behind: Some(Behind {
            sigma: SIGMA,
            within: None,
        }),
        merged: glass,
        ..Group::default()
    };
    vec![shape, group(about, Vec::new())]
}

/// How much one row of pixels covers.
fn row(picture: &Picture) -> Vec<f64> {
    let [width, height] = picture.size.map(|side| side as usize);
    let pixels = paint(&mut painter(), picture, Quality::Finished);
    let row = &pixels[height / 2 * width..][..width];
    row.iter().map(|pixel| f64::from(pixel[3]) / 255.).collect()
}

fn check(name: &str, row: &[f64], expected: impl Fn(f64) -> f64) {
    for (x, painted) in row.iter().enumerate() {
        let expected = expected(x as f64 + 0.5);
        let off = (painted - expected).abs() * 255.;
        assert!(off < 2.5, "{name}, {x}: {painted:.3}, {expected:.3}");
    }
}

/// How much is left of a shape that ends at a point and was softened.
fn soft(end: f64, sigma: f64) -> impl Fn(f64) -> f64 {
    move |x| below((end - x) / sigma)
}

#[test]
fn the_outermost_colors_go_on_past_a_scene() {
    let shown = |things: Vec<Thing>| row(&Picture::of(SIZE, items(&things)));
    let nothing = |_| 0.;
    // Whatever stands beside the picture isn't there for glass alone, nor for
    // glass that has effects itself.
    check("alone", &shown(seen(-5., None)), nothing);
    let shaded = Merged {
        effects: falls(30.).merged.unwrap().effects,
        blend: Blend::Normal,
    };
    check("its own", &shown(seen(-5., Some(shaded))), nothing);
    // Nor for a scene inside of a group.
    let scene = Tree {
        extent: SIZE.map(f64::from),
        background: None,
        view: Place::HERE,
        inside: seen(-5., None),
    };
    let scene = Thing {
        place: Place::HERE,
        what: What::Scene(scene),
    };
    check(
        "a scene",
        &shown(vec![group(falls(30.), vec![scene])]),
        nothing,
    );
    // The outermost column shows it, so it goes on.
    check("inside", &shown(seen(900., None)), |_| 1.);
}

#[test]
fn glass_sees_as_far_as_the_effects_around_it() {
    let shown = |things: Vec<Thing>| row(&Picture::of(SIZE, items(&things)));
    let shaded = |end: f64| {
        let image = soft(end, SIGMA.into());
        move |x: f64| image(x) + (1. - image(x)) * image(x - 30.)
    };
    let glass = || seen(-5., None);
    let merged = Group {
        merged: Some(Merged::new(Blend::Normal)),
        ..Group::default()
    };
    let masked = Group {
        mask: Some(Mask::Outline {
            place: Place::HERE,
            outline: Shared::new(Outline::Ellipse(Bounds {
                min: [-900.; 2],
                max: [900.; 2],
            })),
        }),
        ..Group::default()
    };
    for (name, things) in [
        ("nothing between", glass()),
        ("a plain group", vec![group(Group::default(), glass())]),
        ("a merged group", vec![group(merged, glass())]),
        ("a masked group", vec![group(masked, glass())]),
    ] {
        let things = vec![group(falls(30.), things)];
        check(name, &shown(things.clone()), shaded(-5.));
        let scene = Tree {
            extent: SIZE.map(f64::from),
            background: None,
            view: Place::HERE,
            inside: things,
        };
        let scene = Thing {
            place: Place::HERE,
            what: What::Scene(scene),
        };
        check(name, &shown(vec![scene]), shaded(-5.));
    }
    // Farther out nobody looks. There the outermost colors go on.
    let nothing = |_| 0.;
    let far = group(falls(30.), seen(-32., None));
    check("too far", &shown(vec![far]), nothing);
    let left = group(falls(-30.), glass());
    check("the other way", &shown(vec![left]), nothing);
    // A blur of 4 looks 12 pixels far.
    let near = group(blur(4.), seen(-11., None));
    check("near", &shown(vec![near]), soft(-11., 41_f64.sqrt()));
    let far = group(blur(4.), seen(-13., None));
    check("beyond", &shown(vec![far]), nothing);
}

#[test]
fn a_plane_has_no_edge_for_glass() {
    let shown = |things: Vec<Thing>| {
        let mut view = view(lens(), vec![(Pose::at([0.; 3]), items(&things))]);
        view.background = None;
        row(&view.picture())
    };
    let image = || soft(-5., SIGMA.into());
    check("alone", &shown(seen(-5., None)), image());
    let shaded = vec![group(falls(30.), seen(-5., None))];
    check("in a group", &shown(shaded), |x| {
        image()(x) + (1. - image()(x)) * image()(x - 30.)
    });
}
