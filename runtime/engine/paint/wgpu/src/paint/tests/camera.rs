//! What a camera makes of the finished image of its scene. Past the edges of
//! that its outermost colors go on. So it has to look like a group in which
//! everything really goes on, cut by the edges.
use super::{
    random::Random,
    space::{crossing, open, view},
    *,
};
use nothing_picture::{Behind, Place};

pub(super) const EXTENT: [f64; 2] = [60., 40.];

/// Stripes that go on for so long past the edges that nobody sees their ends.
const FAR: f32 = 4000.;

/// Some of the stripes are see-through, and there is nothing between two of
/// them.
pub(super) fn stripes(far: f32, turned: bool) -> Items {
    let mut items = Items::default();
    for (from, to, color) in [
        (-far, 17.4, color(0.9, 0.3, 0.1, 1.)),
        (17.4, 21.1, color(0.1, 0.4, 0.8, 1.)),
        (23.6, 30.2, color(0.2, 0.7, 0.3, 0.6)),
        (35.3, far, color(1., 0.9, 0.6, 0.8)),
    ] {
        let (min, max) = ([from, -far], [to, far]);
        let flip = |[x, y]: [f32; 2]| if turned { [y, x] } else { [x, y] };
        items.push(
            Place::HERE,
            drawing(rect(flip(min), flip(max)), plain(color)),
        );
    }
    items
}

pub(super) fn scene(extent: [f64; 2], items: Items, effects: Vec<Effect>) -> Kind {
    Kind::Scene(Shared::new(Scene {
        extent,
        background: None,
        content: Content::Flat {
            view: Place::HERE,
            items,
        },
        effects,
    }))
}

/// What such a scene has to look like: everything goes on past its edges, and
/// they cut it at the end.
pub(super) fn goes_on(place: Place, extent: [f64; 2], inside: Items, steps: Vec<Effect>) -> Items {
    let mut items = Items::default();
    let open = items.open();
    for thing in inside.iter() {
        items.push(thing.item.place, thing.item.kind.clone());
    }
    let edges = Mask::Outline {
        place: Place::HERE,
        outline: rect([0.; 2], extent.map(|side| side as f32)),
    };
    let about = Group {
        mask: Some(edges),
        ..effects(steps)
    };
    items.close(open, place, about);
    items
}

pub(super) fn placed(place: Place, kind: Kind) -> Items {
    let mut items = Items::default();
    items.push(place, kind);
    items
}

pub(super) fn moved(x: f32, y: f32) -> Place {
    Place::HERE.moved([x, y].map(f64::from))
}

/// On whole pixels, between them, stretched, mirrored, and turned.
pub(super) fn places() -> [Place; 7] {
    let turned = |degrees: f32, [wide, high]: [f32; 2], [x, y]: [f32; 2]| {
        let (sine, cosine) = degrees.to_radians().sin_cos();
        Place {
            across: [cosine * wide, -sine * high, x].map(f64::from),
            down: [sine * wide, cosine * high, y].map(f64::from),
        }
    };
    [
        moved(10., 7.),
        moved(10.3, 7.6),
        turned(0., [1.13, 0.87], [4.2, 9.9]),
        turned(180., [1.2, -1.1], [77.7, 5.1]),
        turned(90., [1.3, 1.1], [60.4, 2.3]),
        turned(11., [1., 1.], [14.1, 4.4]),
        turned(-52., [1.1, 0.8], [8.2, 45.]),
    ]
}

const SIZE: [u32; 2] = [84, 68];

fn finished(painter: &mut Painter, items: Items) -> Vec<[u8; 4]> {
    paint(painter, &Picture::of(SIZE, items), Quality::Finished)
}

/// The pixel where two pictures are farthest apart.
pub(super) fn farthest(one: &[[u8; 4]], other: &[[u8; 4]]) -> (u8, String) {
    let pairs = one.iter().zip(other).enumerate();
    let far = pairs.map(|(at, (one, other))| {
        let far = (0..4).map(|part| one[part].abs_diff(other[part])).max();
        (far.unwrap(), at, one, other)
    });
    let (far, at, one, other) = far.max_by_key(|(far, ..)| *far).unwrap();
    let pixel = [at % SIZE[0] as usize, at / SIZE[0] as usize];
    (far, format!("{pixel:?} is {one:?}, not {other:?}"))
}

pub(super) fn shadow(sigma: f32, offset: [f32; 2]) -> Shadow {
    Shadow {
        sigma,
        offset,
        color: color(0.1, 0.1, 0.4, 0.8),
    }
}

#[test]
fn the_colors_at_its_edges_go_on_for_each_step() {
    let blur = |sigma| Effect::Blur { sigma };
    let drop = |sigma, offset| Effect::DropShadow(shadow(sigma, offset));
    let inner = |sigma, offset| Effect::InnerShadow(shadow(sigma, offset));
    let mut painter = painter();
    for (steps, sharp) in [
        (vec![blur(0.4)], false),
        (vec![blur(1.5)], false),
        (vec![blur(6.)], false),
        (vec![blur(45.)], false),
        (vec![drop(0., [7.3, -4.2])], true),
        (vec![drop(2., [-9., 5.5])], false),
        (vec![inner(1.2, [3., 2.])], false),
        // It comes from far past the edge.
        (vec![drop(3., [900., -700.])], false),
        (vec![inner(0., [-1200., 30.])], true),
        // Each of these sees the edge that the one before it has left.
        (
            vec![drop(1., [0., 9.]), blur(2.), inner(1., [0., -6.])],
            false,
        ),
    ] {
        for place in places() {
            let upright = place.is_upright();
            let allowed = match (upright, sharp) {
                (true, false) => 4,
                // Fewer points of a pixel count where the edge cuts it. So a line
                // that ends there can stand a bit farther aside.
                (true, true) => 26,
                // The group also has what lies outside in the pixels that the
                // edge cuts.
                (false, false) => 16,
                // Past the edge each pixel shows a single one, so what is sharp
                // there has steps.
                (false, true) => continue,
            };
            for turned in [false, true] {
                let camera = scene(EXTENT, stripes(FAR, turned), steps.clone());
                let shown = finished(&mut painter, placed(place, camera));
                let group = goes_on(place, EXTENT, stripes(FAR, turned), steps.clone());
                let (far, text) = farthest(&shown, &finished(&mut painter, group));
                assert!(far <= allowed, "{steps:?} {place:?} {turned}: {text}");
            }
        }
    }
}

/// So little of a shadow that nobody sees it. The painter can't know that.
pub(super) fn hardly() -> Vec<Effect> {
    let mut hardly = shadow(0., [3., 2.]);
    hardly.color.alpha = 1e-4;
    vec![Effect::DropShadow(hardly)]
}

#[test]
fn a_step_that_shows_nothing_changes_nothing() {
    // Numbers round, so an edge on whole pixels can stand a bit beside them.
    let near = [1e-3, -1e-3, 4e-3].map(|off| moved(10. + off, 7. - off));
    let mut painter = painter();
    for seed in 0..6 {
        for place in places().into_iter().chain(near) {
            // Some are thinner than a pixel.
            for extent in [EXTENT, [0.3, 40.], [47.7, 0.6]] {
                let mut one = Random(9000 + seed).picture(seed % 2 == 0).scene();
                one.extent = extent;
                one.background = [None, Some(color(0.2, 0.4, 0.9, 0.7))][seed as usize % 3 / 2];
                let mut painted = |effects| {
                    one.effects = effects;
                    let mut items = Items::default();
                    let open = items.open();
                    items.push(place, Kind::Scene(Shared::new(one.clone())));
                    let around = Group {
                        opacity: 0.8,
                        mask: Some(Mask::Outline {
                            place: Place::HERE,
                            outline: rect([12., 9.], [70., 60.]),
                        }),
                        ..Group::default()
                    };
                    items.close(open, Place::HERE, around);
                    finished(&mut painter, items)
                };
                let without = painted(Vec::new());
                let (far, text) = farthest(&painted(hardly()), &without);
                // The device rounds corners, so one of 64 points can lie on the
                // other side of an edge.
                assert!(far <= 5, "{seed} {place:?} {extent:?}: {text}");
                let idle = vec![Effect::Blur { sigma: 0. }];
                assert!(painted(idle) == without, "{seed} {place:?} {extent:?}");
            }
        }
    }
}

fn steps() -> Vec<Effect> {
    vec![
        Effect::DropShadow(shadow(2., [-11., 6.])),
        Effect::Blur { sigma: 1.5 },
        Effect::InnerShadow(shadow(3., [4., -5.])),
    ]
}

/// The planes of a lens, glass, and a scene that has a camera with steps too.
fn scenes() -> Vec<Scene> {
    let mut lens = view(open(3.), crossing()).picture().scene;
    lens.background = None;
    let mut inner = Random(77).picture(true).scene();
    inner.effects = steps();
    let mut items = placed(places()[5], Kind::Scene(Shared::new(inner)));
    let open = items.open();
    items.push(moved(3., 4.), Kind::Scene(Shared::new(lens.clone())));
    let glass = Group {
        behind: Some(Behind {
            sigma: 4.,
            within: Some(rect([5.5, 6.5], [40.2, 30.1])),
        }),
        ..Group::default()
    };
    items.close(open, Place::HERE, glass);
    vec![lens, Picture::of(SIZE, items).scene]
}

fn seen(mut scene: Scene, effects: Vec<Effect>) -> Picture {
    scene.effects = effects;
    Picture {
        size: scene.extent.map(|side| side as u32),
        scale: [1.; 2],
        scene,
    }
}

#[test]
fn it_works_on_what_the_scene_shows_in_the_end() {
    let mut painter = painter();
    let mut paint = |picture: &Picture| paint(&mut painter, picture, Quality::Finished);
    for (number, scene) in scenes().into_iter().enumerate() {
        let shown = seen(scene.clone(), Vec::new());
        let bytes = paint(&shown).concat();
        let format = Format::Color(Alpha::Premultiplied);
        let image = Pixels::new(shown.size, format, Arc::new(bytes)).unwrap();
        let mut footage = Picture::of(shown.size, placed(Place::HERE, Kind::Footage(image)));
        footage.scene.effects = steps();
        let (one, other) = (paint(&seen(scene, steps())), paint(&footage));
        let far = one.iter().flatten().zip(other.iter().flatten());
        let far = far.map(|(one, other)| one.abs_diff(*other)).max();
        // Footage has whole bytes.
        assert!(far <= Some(2), "{number}: {far:?}");
    }
}

/// Also if the picture is painted in windows, and where that needs so much that
/// it is painted smaller first. Then the edge no longer lies on whole pixels.
#[test]
fn it_shows_the_same_with_little_room() {
    let mut inner = Random(77).picture(true).scene();
    inner.effects = steps();
    let items = placed(places()[5], Kind::Scene(Shared::new(inner)));
    let windows = seen(Picture::of(SIZE, items).scene, steps());
    let mut painter = painter();
    let one = paint(&mut painter, &windows, Quality::Finished);
    for room in [5000, 3500] {
        let other = squeezed(&mut painter, &windows, Quality::Finished, room);
        let (far, text) = farthest(&bytes(&other.unwrap()), &one);
        assert!(f64::from(far) <= coarse_on_windows(), "{room}: {text}");
    }
    for turned in [false, true] {
        let (extent, blur) = ([83., 67.], vec![Effect::Blur { sigma: 30. }]);
        let shown = placed(
            Place::HERE,
            scene(extent, stripes(FAR, turned), blur.clone()),
        );
        let group = goes_on(Place::HERE, extent, stripes(FAR, turned), blur);
        let [shown, group] = [shown, group].map(|items| Picture::of(SIZE, items));
        for room in [4000, 2000, 700] {
            let mut paint = |picture| {
                let painted = squeezed(&mut painter, picture, Quality::Finished, room);
                bytes(&painted.unwrap())
            };
            let (far, text) = farthest(&paint(&shown), &paint(&group));
            assert!(far <= 4, "{turned} {room}: {text}");
        }
    }
}
