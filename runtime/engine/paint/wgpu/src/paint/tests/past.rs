//! What glass sees past the edges of its scene. A white shape ends left of the
//! picture there, and glass lies over it.
use super::{
    soft::below,
    space::{lens, view},
    tree::{Thing, Tree, What, items},
    *,
};
use nothing_picture::{Behind, Look, Pose, Shader};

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

/// A shape that ends at `end`, and glass over all of it and farther.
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
            within: Some(rect([-900.; 2], [900.; 2])),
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

/// An author's shader can read anything. This one leaves all as it is.
fn keeps() -> Group {
    let shader = Shared::new(Shader {
        file: "keeps.wgsl".into(),
        text: "fn effect(p: vec2f, color: vec4f) -> vec4f { return color; }".into(),
    });
    effects(vec![Effect::Look(Look::new(shader, vec![], 0.))])
}

/// What glass shows of a shape that ends there. Past the picture that is what
/// it shows at its edge.
fn behind(end: f64, sigma: f64) -> impl Fn(f64) -> f64 {
    move |x| match end {
        _ if end < 0. => 0.,
        _ if end > f64::from(SIZE[0]) => 1.,
        _ => soft(end, sigma)(x),
    }
}

/// How bright a row is at each point.
type Row<'a> = &'a dyn Fn(f64) -> f64;

#[test]
fn effects_around_glass_show_it_nothing_past_a_scene() {
    let shown = |things: Vec<Thing>| row(&Picture::of(SIZE, items(&things)));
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
    let between = [
        ("nothing between", None),
        ("a plain group", Some(Group::default())),
        ("a merged group", Some(merged)),
        ("a masked group", Some(masked)),
    ];
    // The white shape ends left of the picture, in it or right of it.
    for end in [-5_f32, 24., 900.] {
        let image = behind(end.into(), SIGMA.into());
        let blurred = behind(end.into(), 41_f64.sqrt());
        let shaded = |x: f64, by: f64| image(x) + (1. - image(x)) * image(x - by);
        let around: [(&str, Group, Row); 5] = [
            ("a shadow from the left", falls(30.), &|x| shaded(x, 30.)),
            ("one from the right", falls(-30.), &|x| shaded(x, -30.)),
            ("one from far away", falls(900.), &|x| shaded(x, 900.)),
            ("a blur", blur(4.), &blurred),
            ("a look", keeps(), &image),
        ];
        for (effect, around, expected) in &around {
            for (name, between) in &between {
                let glass = seen(end, None);
                let things = match between {
                    Some(between) => vec![group(between.clone(), glass)],
                    None => glass,
                };
                let things = vec![group(around.clone(), things)];
                let name = format!("{end}, {effect}, {name}");
                check(&name, &shown(things.clone()), expected);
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
                check(&name, &shown(vec![scene]), expected);
            }
        }
    }
}

#[test]
fn glass_far_past_a_scene_shows_its_edge() {
    // The white shape only reaches the left edge, and the glass is nowhere near
    // the picture. Its shadow falls there.
    let white = plain(color(1., 1., 1., 1.));
    let shape = Thing {
        place: Place::HERE,
        what: What::One(drawing(rect([-3., -900.], [24., 900.]), white)),
    };
    let about = Group {
        behind: Some(Behind {
            sigma: SIGMA,
            within: Some(rect([-900., -900.], [-830., 900.])),
        }),
        ..Group::default()
    };
    let glass = group(about, Vec::new());
    let things = [group(falls(900.), vec![shape, glass])];
    check(
        "far past it",
        &row(&Picture::of(SIZE, items(&things))),
        |_| 1.,
    );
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
