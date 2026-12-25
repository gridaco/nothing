//! Looks among everything else that a picture has: other steps, groups, masks and
//! planes.
use super::*;
use crate::paint::tests::{
    camera::shadow,
    space::{open, turned, view},
    windows,
};
use nothing_picture::{Plane, Space};

/// Puts a group somewhere, with what is in it.
type Setting = fn(Group, Vec<(Place, Kind)>) -> Items;

/// Where something can stand.
fn settings() -> Vec<(&'static str, Setting)> {
    fn scene_of(items: Items, content: impl FnOnce(Items) -> Content) -> Kind {
        Kind::Scene(Shared::new(Scene {
            extent: SIZE.map(f64::from),
            background: None,
            content: content(items),
            effects: Vec::new(),
        }))
    }
    fn on_a_plane(items: Items, radius: f64) -> Items {
        let lens = view(open(radius), Vec::new()).lens;
        // It goes away to the right, and comes nearer farther down.
        let pose = turned([12., 9., 14.], 48., -25.);
        let kind = scene_of(items, |items| {
            let planes = vec![Plane { pose, items }];
            Content::Space(Space { lens, planes })
        });
        placed(Place::HERE, kind)
    }
    vec![
        ("alone", |about, inside| grouped(places()[1], about, inside)),
        ("blended", |mut about, inside| {
            about.opacity = 0.7;
            about.merged.as_mut().unwrap().blend = Blend::Multiply;
            let wall = drawing(rect([3., 2.], [50., 60.]), plain(color(0.9, 0.7, 0.4, 1.)));
            let mut items = placed(Place::HERE, wall);
            let open = items.open();
            for (place, kind) in inside {
                items.push(place, kind);
            }
            items.close(open, places()[5], about);
            items
        }),
        ("a mask", |about, inside| {
            let mut items = Items::default();
            let open = items.open();
            items.push(Place::HERE, drawing(rect([0.; 2], [80., 60.]), plain(INK)));
            let mask = grouped(places()[1], about, inside);
            items.close_masked(
                open,
                Place::HERE,
                Group::default(),
                mask,
                Reading::Brightness,
            );
            items
        }),
        ("in a placed scene", |about, inside| {
            let items = grouped(moved(4.4, 3.1), about, inside);
            placed(
                places()[5],
                scene_of(items, |items| Content::Flat {
                    view: moved(1.5, 2.),
                    items,
                }),
            )
        }),
        ("on a plane", |about, inside| {
            on_a_plane(grouped(moved(2.2, 3.7), about, inside), 0.)
        }),
        ("on a plane, out of focus", |about, inside| {
            on_a_plane(grouped(moved(2.2, 3.7), about, inside), 5.)
        }),
    ]
}

/// The mean difference of the box of pixels where two pictures are farthest
/// apart. If an edge is only softer in one of them, there is hardly any.
fn farthest_box(one: &[[u8; 4]], other: &[[u8; 4]]) -> (f64, [usize; 2]) {
    const SIDE: usize = 12;
    let [wide, high] = SIZE.map(|side| side as usize);
    let mean = |x: usize, y: usize| {
        let mut sum = [0.; 4];
        for at in (0..SIDE * SIDE).map(|n| (y + n / SIDE) * wide + x + n % SIDE) {
            for (part, sum) in sum.iter_mut().enumerate() {
                *sum += f64::from(one[at][part]) - f64::from(other[at][part]);
            }
        }
        let far = sum.into_iter().map(f64::abs).fold(0., f64::max);
        far / (SIDE * SIDE) as f64
    };
    let boxes = (0..(wide - SIDE) * (high - SIDE)).map(|n| [n % (wide - SIDE), n / (wide - SIDE)]);
    let boxes = boxes.map(|[x, y]| (mean(x, y), [x, y]));
    boxes.max_by(|a, b| a.0.total_cmp(&b.0)).unwrap()
}

#[test]
fn a_look_that_changes_nothing_does_so_everywhere() {
    let mut painter = painter();
    for (name, setting) in settings() {
        for seed in 0..3 {
            let inside = Random(9500 + seed).picture(seed % 2 == 0).scene();
            let mut painted = |steps: Vec<Effect>, quality| {
                let inside = vec![(Place::HERE, Kind::Scene(Shared::new(inside.clone())))];
                finished(&mut painter, setting(effects(steps), inside), quality)
            };
            let other = || {
                vec![
                    Effect::Blur { sigma: 1.3 },
                    Effect::DropShadow(shadow(2., [3., 2.])),
                ]
            };
            for quality in [Quality::Draft, Quality::Finished] {
                for (steps, without) in [
                    (vec![look(READ, &[], 0.)], hardly()),
                    (
                        [
                            vec![look(KEEP, &[], 0.)],
                            other(),
                            vec![look(READ, &[], 2.)],
                        ]
                        .concat(),
                        [hardly(), other(), hardly()].concat(),
                    ),
                ] {
                    let (shown, without) = (painted(steps, quality), painted(without, quality));
                    let (count, _) = apart(&shown, &without);
                    let (far, text) = farthest(&shown, &without);
                    assert!(count <= 2 && far <= 4, "{name} {seed} {quality:?}: {text}");
                }
            }
        }
    }
}

/// What a shader draws by its points has edges like any shape's.
#[test]
fn a_look_can_draw_as_smoothly_as_a_shape() {
    let mut painter = painter();
    let [x, y, wide] = numbers([24.3, 18.6, 9.4]);
    let dot = Outline::Ellipse(Bounds {
        min: [24.3 - 9.4, 18.6 - 9.4],
        max: [24.3 + 9.4, 18.6 + 9.4],
    });
    let dot = Shared::new(dot);
    for (name, setting) in settings() {
        for quality in [Quality::Draft, Quality::Finished] {
            let mut painted = |steps, inside| {
                let items = setting(effects(steps), inside);
                finished(&mut painter, items, quality)
            };
            let step = look(DOT, &[x, y, wide, Value::Color(INK)], 0.);
            let shown = painted(vec![step], thing([4., 3.], [44., 33.]));
            let there = drawing(Shared::clone(&dot), plain(INK));
            let drawn = painted(hardly(), vec![(Place::HERE, there)]);
            let (far, text) = farthest(&shown, &drawn);
            let (mean, at) = farthest_box(&shown, &drawn);
            let text = format!("{name} {quality:?}: {text}, around {at:?} {mean:.1}");
            let most = if quality == Quality::Draft { 60 } else { 26 };
            assert!(far <= most && mean < 1.2, "{text}");
        }
    }
}

/// What a shadow without any blur does.
const CAST: &str = "fn effect(p: vec2f, color: vec4f, x: f32, y: f32, ink: vec4f) -> vec4f {
    return color + ink * source(p - vec2f(x, y)).a * (1.0 - color.a);
}";

#[test]
fn a_look_can_do_what_a_shadow_does() {
    let mut painter = painter();
    let ink = color(0.1, 0.1, 0.4, 0.8);
    for (name, setting) in settings() {
        let [x, y] = numbers([4., 3.]);
        let steps = vec![look(CAST, &[x, y, Value::Color(ink)], 4.)];
        let falls = Effect::DropShadow(Shadow {
            sigma: 0.,
            offset: [4., 3.],
            color: ink,
        });
        for quality in [Quality::Draft, Quality::Finished] {
            let mut painted = |steps| {
                let inside = thing([4., 3.], [44., 33.]);
                finished(&mut painter, setting(effects(steps), inside), quality)
            };
            let (shown, falls) = (painted(steps.clone()), painted(vec![falls.clone()]));
            let (far, text) = farthest(&shown, &falls);
            let (mean, at) = farthest_box(&shown, &falls);
            // Between two pixels colors change evenly. So an edge that doesn't
            // move by whole pixels can be off by a quarter.
            let text = format!("{name} {quality:?}: {text}, around {at:?} {mean:.1}");
            assert!(far <= 52 && mean < 5., "{text}");
        }
    }
}

/// Several in one list, with other steps between them, and one on something
/// inside. All of them know where the ones before can have painted.
#[test]
fn looks_can_follow_each_other() {
    let mut painter = painter();
    let falls = Effect::DropShadow(Shadow {
        sigma: 0.,
        offset: [3., 2.],
        color: color(0.4, 0.1, 0.1, 0.5),
    });
    // Everything moves by whole pixels there.
    let place = |across, down| Place { across, down };
    for place in [
        moved(10., 7.),
        place([0., -1., 62.], [1., 0., 3.]),
        place([-1., 0., 75.], [0., 1., 5.]),
        place([2., 0., -20.], [0., 2., -15.]),
    ] {
        let mut items = Items::default();
        let open = items.open();
        let inside = items.open();
        for (place, kind) in thing([5., 6.], [21., 18.]) {
            items.push(place, kind);
        }
        let fill = look(FILL, &[Value::Color(INK)], 3.);
        items.close(inside, moved(2., 1.), effects(vec![fill]));
        let steps = vec![
            look(SHIFT, &numbers([-10., -5.]), 10.),
            look(FLIP, &numbers([60.]), 60.),
            falls.clone(),
            look(SHIFT, &numbers([4., 2.]), 4.),
        ];
        items.close(open, place, effects(steps));
        let shown = finished(&mut painter, items, Quality::Finished);

        // It has moved from the left, to the other side, and back a bit.
        let there = drawing(rect([20., 7.], [42., 25.]), plain(INK));
        let steps = effects(vec![falls.clone()]);
        let drawn = grouped(place, steps, vec![(Place::HERE, there)]);
        let drawn = finished(&mut painter, drawn, Quality::Finished);
        let (far, text) = farthest(&shown, &drawn);
        assert!(far <= 1, "{place:?}: {text}");
    }
}

/// Whatever a painter has painted before, and in which order.
#[test]
fn a_look_always_gives_the_same_pixels() {
    let pictures: Vec<_> = (0..4)
        .map(|seed| {
            let mut picture = windows::picture(seed);
            picture.scene.effects = vec![look(WAVE, &numbers([seed as f32 * 3.]), 0.)];
            picture
        })
        .collect();
    let mut one = painter();
    let mut paint = |picture| self::paint(&mut one, picture, Quality::Draft);
    let first: Vec<_> = pictures.iter().map(&mut paint).collect();
    for (picture, first) in pictures.iter().zip(&first).rev() {
        assert!(paint(picture) == *first);
        assert!(self::paint(&mut painter(), picture, Quality::Draft) == *first);
    }
}
