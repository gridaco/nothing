//! Shaders that an author wrote, as steps of groups and of cameras. They are
//! compared with groups that show the same without one.
mod among;
mod files;
mod large;
mod studies;

use super::{
    camera::{EXTENT, farthest, goes_on, hardly, moved, placed, places, scene, stripes},
    random::Random,
    soft::{Light, grouped},
    *,
};
use crate::pixels::ToPixels;
use nothing_picture::{Look, Shader, Value};

const SIZE: [u32; 2] = [84, 68];

const KEEP: &str = "fn effect(p: vec2f, color: vec4f) -> vec4f { return color; }";
const READ: &str = "fn effect(p: vec2f, color: vec4f) -> vec4f { return source(p); }";
/// One color, wherever it paints.
const FILL: &str = "fn effect(p: vec2f, color: vec4f, ink: vec4f) -> vec4f { return ink; }";
/// Something round, by its points alone.
const DOT: &str =
    "fn effect(p: vec2f, color: vec4f, x: f32, y: f32, wide: f32, ink: vec4f) -> vec4f {
    return ink * step(distance(p, vec2f(x, y)), wide);
}";
const SHIFT: &str = "fn effect(p: vec2f, color: vec4f, x: f32, y: f32) -> vec4f {
    return source(p + vec2f(x, y));
}";
/// Reads up to `size` beside a point.
const WAVE: &str = "fn effect(p: vec2f, color: vec4f, size: f32) -> vec4f {
    return source(p + size * vec2f(sin(p.y * 0.13), cos(p.x * 0.17)));
}";
const FLIP: &str = "fn effect(p: vec2f, color: vec4f, x: f32) -> vec4f {
    return source(vec2f(x - p.x, p.y));
}";

fn look(text: &str, values: &[Value], reach: f32) -> Effect {
    let (file, text) = ("looks/mine.wgsl".into(), text.to_owned());
    let shader = Shared::new(Shader { file, text });
    Effect::Look(Look::new(shader, values.to_vec(), reach))
}

fn numbers<const N: usize>(numbers: [f32; N]) -> [Value; N] {
    numbers.map(Value::Number)
}

fn finished(painter: &mut Painter, items: Items, quality: Quality) -> Vec<[u8; 4]> {
    paint(painter, &Picture::of(SIZE, items), quality)
}

#[test]
fn a_look_that_changes_nothing_changes_nothing() {
    let near = [1e-3, -1e-3, 4e-3].map(|off| moved(10. + off, 7. - off));
    let mut painter = painter();
    for seed in 0..6 {
        for place in places().into_iter().chain(near) {
            let inside = Random(9300 + seed).picture(seed % 2 == 0).scene();
            let mut painted = |steps: Vec<Effect>, quality| {
                let mut items = Items::default();
                let open = items.open();
                items.push(Place::HERE, Kind::Scene(Shared::new(inside.clone())));
                let about = Group {
                    opacity: 0.8,
                    ..effects(steps)
                };
                items.close(open, place, about);
                finished(&mut painter, items, quality)
            };
            for quality in [Quality::Draft, Quality::Finished] {
                let without = painted(hardly(), quality);
                for steps in [
                    vec![look(KEEP, &[], 0.)],
                    vec![look(READ, &[], 0.)],
                    vec![look(KEEP, &[], 0.), look(READ, &[], 0.)],
                ] {
                    let shown = painted(steps, quality);
                    // The device rounds corners, so one of 64 points can lie on
                    // the other side of an edge.
                    let (count, _) = apart(&shown, &without);
                    let (far, text) = farthest(&shown, &without);
                    assert!(
                        count <= 2 && far <= 4,
                        "{seed} {place:?} {quality:?}: {text}"
                    );
                }
            }
        }
    }
}

/// A group with something in it that has a hole and a color which is half
/// see-through, and that reaches from one point to another.
fn thing([left, top]: [f32; 2], [right, bottom]: [f32; 2]) -> Vec<(Place, Kind)> {
    let ink = |alpha| plain(color(0.8, 0.3, 0.1, alpha));
    let part = |from: [f32; 2], to: [f32; 2]| {
        let at = |[x, y]: [f32; 2]| [left + (right - left) * x, top + (bottom - top) * y];
        rect(at(from), at(to))
    };
    vec![
        (Place::HERE, drawing(part([0., 0.], [0.4, 0.7]), ink(1.))),
        (Place::HERE, drawing(part([0.5, 0.2], [1., 1.]), ink(0.5))),
    ]
}

const INK: Color = Color {
    red: 0.2,
    green: 0.6,
    blue: 0.9,
    alpha: 1.,
};

#[test]
fn it_paints_in_the_box_of_all_that_came_before() {
    let mut painter = painter();
    let half = Color { alpha: 0.5, ..INK };
    for place in places() {
        for ink in [INK, half] {
            for (before, reach) in [(None, 0.), (None, 3.4), (Some(2.), 0.), (Some(1.2), 1.5)] {
                let (min, max) = ([6.3, 4.1], [38.6, 27.9]);
                let mut steps: Vec<_> = before
                    .map(|sigma| Effect::Blur { sigma })
                    .into_iter()
                    .collect();
                steps.push(look(FILL, &[Value::Color(ink)], reach));
                let items = grouped(place, effects(steps), thing(min, max));
                let shown = finished(&mut painter, items, Quality::Exact);
                let by = reach + 3. * before.unwrap_or(0.);
                let filled = rect(min.map(|at| at - by), max.map(|at| at + by));
                let mut items = Items::default();
                items.push(place, drawing(filled, plain(ink)));
                let drawn = finished(&mut painter, items, Quality::Exact);
                let (far, text) = farthest(&shown, &drawn);
                assert!(far <= 8, "{place:?} {before:?} {reach}: {text}");
            }
        }
    }
}

#[test]
fn its_points_are_in_units_of_the_group() {
    let mut painter = painter();
    // Both know an edge only by some points of each pixel, and by others.
    for (quality, most) in [
        (Quality::Draft, 40),
        (Quality::Finished, 24),
        (Quality::Exact, 18),
    ] {
        for place in places() {
            for outer in [Place::HERE, places()[5], moved(3., -2.)] {
                let [x, y, wide] = numbers([21.4, 16.2, 9.3]);
                let inputs = [x, y, wide, Value::Color(INK)];
                let steps = effects(vec![look(DOT, &inputs, 0.)]);
                let inside = grouped(place, steps, thing([2., 1.], [44., 31.]));
                let dot = Outline::Ellipse(Bounds {
                    min: [21.4 - 9.3, 16.2 - 9.3],
                    max: [21.4 + 9.3, 16.2 + 9.3],
                });
                let mut drawn = Items::default();
                drawn.push(place, drawing(Shared::new(dot), plain(INK)));
                let mut painted = |items: Items| {
                    let scene = Scene {
                        extent: [80., 60.],
                        background: None,
                        effects: Vec::new(),
                        content: Content::Flat {
                            view: Place::HERE,
                            items,
                        },
                    };
                    let mut items = Items::default();
                    items.push(outer, Kind::Scene(Shared::new(scene)));
                    finished(&mut painter, items, quality)
                };
                let (shown, drawn) = (painted(inside), painted(drawn));
                let (far, text) = farthest(&shown, &drawn);
                assert!(far <= most, "{quality:?} {place:?} {outer:?}: {text}");
            }
        }
    }
}

/// What lies between four pixels, mixed as light.
fn between(light: &Light, [x, y]: [f64; 2]) -> Shade {
    let at = [x, y].map(|at| (at - 0.5).floor() as i32);
    let part = [x - 0.5 - f64::from(at[0]), y - 0.5 - f64::from(at[1])];
    let mut sum = [0.; 4];
    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let share = |by: i32, part: f64| if by == 1 { part } else { 1. - part };
        let share = share(dx, part[0]) * share(dy, part[1]);
        let shade = light.at([at[0] + dx, at[1] + dy]);
        for (sum, part) in sum.iter_mut().zip(shade) {
            *sum += part * share;
        }
    }
    sum
}

/// Around the middle of what the tests below look at.
const TURN: &str = "fn effect(p: vec2f, color: vec4f, much: f32, sine: f32) -> vec4f {
    let middle = vec2f(27.0, 21.0);
    let cosine = sqrt(1.0 - sine * sine);
    return source(middle + much * mat2x2f(cosine, -sine, sine, cosine) * (p - middle));
}";

/// A step that looks somewhere else, and the way there from the units of a
/// point.
fn ways() -> Vec<(Effect, ToPixels)> {
    let shift = |by: [f32; 2]| {
        let to = ToPixels::scaled([1.; 2]).moved(by.map(f64::from));
        (look(SHIFT, &numbers(by), 30.), to)
    };
    let turn = |much: f64, sine: f64| {
        let step = look(TURN, &numbers([much as f32, sine as f32]), 30.);
        let (a, b) = (much * (1. - sine * sine).sqrt(), much * sine);
        let row = |[a, b]: [f64; 2], middle: f64| [a, b, middle - a * 27. - b * 21.];
        let (across, down) = (row([a, b], 27.), row([-b, a], 21.));
        (step, ToPixels { across, down })
    };
    let flip = ToPixels {
        across: [-1., 0., 54.],
        down: [0., 1., 0.],
    };
    vec![
        shift([0., 0.]),
        shift([3., -2.]),
        shift([0.5, 0.]),
        shift([2.5, 1.25]),
        shift([-7.3, 4.9]),
        (look(FLIP, &numbers([54.]), 30.), flip),
        turn(1., 0.6),
        turn(0.37, 0.),
        turn(0.4, -0.7),
        // Many pixels fall together on each one.
        turn(1.8, 0.),
        turn(2.6, 0.3),
        turn(7., 0.),
    ]
}

/// What a shader looks up is as sharp as the picture, whether it moves, turns or
/// enlarges it. If it makes it smaller, that looks as if it were drawn so.
#[test]
fn a_look_reads_the_picture_between_its_pixels() {
    let mut painter = painter();
    let inside = || thing([14., 12.], [40., 30.]);
    for place in places() {
        let sharp = Light::of(grouped(place, Group::default(), inside()), SIZE, 60);
        let there = ToPixels::scaled([1.; 2]).stand(&place);
        for (step, to) in ways() {
            let steps = effects(vec![step]);
            let shown = grouped(place, steps, inside());
            let shown = finished(&mut painter, shown, Quality::Finished);
            let from = there.after(&to).after(&there.back().unwrap());
            let stretch = from.stretch();
            if stretch > 1.5 {
                let small = there.after(&to.back().unwrap());
                let [across, down] = [small.across, small.down].map(|row| row.map(|n| n as f32));
                let drawn = grouped(Place { across, down }, Group::default(), inside());
                let drawn = finished(&mut painter, drawn, Quality::Finished);
                let (far, text) = farthest(&shown, &drawn);
                // What is hardly smaller is still as soft as if it were turned.
                let most = [50, 24, 12][(stretch > 2.) as usize + (stretch > 4.) as usize];
                assert!(far <= most, "{to:?} {place:?}: {text}");
                continue;
            }
            // Some of them get a bit smaller one way, so more falls together.
            let most = if stretch > 1.001 { 20. } else { 6. };
            for (at, bytes) in shown.iter().enumerate() {
                let pixel = [at % SIZE[0] as usize, at / SIZE[0] as usize];
                let middle = pixel.map(|at| at as f64 + 0.5);
                let shade = change(between(&sharp, from.at(middle)), stored);
                let shade = shade.map(|part| part * 255.);
                let off = (0..4).map(|part| (f64::from(bytes[part]) - shade[part]).abs());
                assert!(
                    off.fold(0., f64::max) < most,
                    "{to:?} {place:?}: {pixel:?} is {bytes:?}, not {shade:.1?}"
                );
            }
        }
    }
}

/// White where a picture is bright enough, and black elsewhere.
const INKED: &str = "fn effect(p: vec2f, color: vec4f, much: f32) -> vec4f {
    let bright = max(color, source(p)).rgb;
    let is_white = dot(bright, vec3f(0.2126, 0.7152, 0.0722)) > much * color.a;
    return vec4f(vec3f(select(0.0, color.a, is_white)), color.a);
}";

/// Within a pixel the colors change, so that an edge which a look finds is
/// smooth. But they never go past those that are there.
#[test]
fn a_look_finds_no_color_that_is_not_there() {
    let mut painter = painter();
    let gray = |shade| plain(color(shade, shade, shade, 1.));
    let inked = |much| effects(vec![look(INKED, &numbers([much]), 0.)]);
    let dot = Outline::Ellipse(Bounds {
        min: [22.3, 9.1],
        max: [35.8, 22.6],
    });
    for place in places() {
        // All of it is darker than what the look finds.
        let inside = vec![
            (Place::HERE, drawing(rect([4., 3.], [41., 30.]), gray(0.1))),
            (Place::HERE, drawing(rect([7., 6.], [20., 27.]), gray(0.35))),
            (Place::HERE, drawing(Shared::new(dot.clone()), gray(0.35))),
        ];
        let items = grouped(place, inked(0.15), inside);
        let shown = finished(&mut painter, items, Quality::Finished);
        let found = shown.iter().position(|bytes| bytes[..3] != [0; 3]);
        let pixel = found.map(|at| [at % SIZE[0] as usize, at / SIZE[0] as usize]);
        assert_eq!(pixel, None, "{place:?}");
    }

    // An edge through the middle of a pixel, and all four sides are the same.
    let mut shares = Vec::new();
    for much in [0.05, 0.2, 0.35, 0.6] {
        let inside = vec![
            (Place::HERE, drawing(rect([4., 3.], [44., 43.]), gray(0.1))),
            (
                Place::HERE,
                drawing(rect([10.5, 9.5], [30.5, 29.5]), gray(0.9)),
            ),
        ];
        let items = grouped(Place::HERE, inked(much), inside);
        let shown = finished(&mut painter, items, Quality::Finished);
        let red = |x: usize, y: usize| shown[y * SIZE[0] as usize + x][0];
        let sides = [red(10, 20), red(30, 20), red(20, 9), red(20, 29)];
        assert_eq!(sides, [sides[0]; 4], "{much}");
        assert_eq!((red(9, 20), red(11, 20)), (0, 255), "{much}");
        shares.push(sides[0]);
    }
    let is_smooth = shares.is_sorted_by(|one, next| one > next) && shares[1..3] != [0, 255];
    assert!(is_smooth, "{shares:?}");
}

/// What a function gets and gives is light, multiplied by its alpha, and so is
/// the color of a control. What isn't a color becomes one.
#[test]
fn colors_are_light() {
    let below = [0.8, 0.3, 0.1, 0.6];
    let [red, green, blue, alpha] = below;
    let lit = change([red * alpha, green * alpha, blue * alpha, alpha], light);
    let ink = [0.2, 0.6, 0.9, 0.5];
    let half = change([0.1, 0.3, 0.45, 0.5], light);
    // Numbers that a file can't write.
    let none = "let none = bitcast<f32>(u32(color.a) | 0x7fc00000u);";
    let endless = "let endless = bitcast<f32>(u32(color.a) | 0x7f800000u);";
    let cases: [(String, Shade); 11] = [
        ("return color * 0.5;".into(), lit.map(|part| part / 2.)),
        ("return vec4f(color.a);".into(), [alpha; 4]),
        (
            "return vec4f(color.rgb * 3.0, color.a);".into(),
            [0, 1, 2, 3].map(|part| {
                if part < 3 {
                    (lit[part] * 3.).min(alpha)
                } else {
                    alpha
                }
            }),
        ),
        ("return ink;".into(), half),
        ("return ink * color.a + source(p) * 0.25;".into(), {
            [0, 1, 2, 3].map(|part| half[part] * alpha + lit[part] / 4.)
        }),
        (
            "return vec4f(-1.0, 0.2, 0.9, 0.5);".into(),
            [0., 0.2, 0.5, 0.5],
        ),
        (
            "return vec4f(0.2, 0.3, 0.4, 7.0);".into(),
            [0.2, 0.3, 0.4, 1.],
        ),
        (
            format!("{none} return vec4f(none, 0.3, 0.3, 0.8);"),
            [0., 0.3, 0.3, 0.8],
        ),
        (
            format!("{none} return vec4f(0.3, 0.3, 0.3, none);"),
            [0.; 4],
        ),
        (format!("{none} return source(vec2f(p.x, none));"), [0.; 4]),
        (
            format!(
                "{endless} return source(vec2f(endless, p.y)) + vec4f(endless, 0.0, 0.0, 0.5);"
            ),
            [0.5, 0., 0., 0.5],
        ),
    ];
    let mut painter = painter();
    for (body, expected) in cases {
        let text = format!("fn effect(p: vec2f, color: vec4f, ink: vec4f) -> vec4f {{ {body} }}");
        let [red, green, blue, alpha] = ink;
        let step = look(&text, &[Value::Color(color(red, green, blue, alpha))], 0.);
        let [red, green, blue, alpha] = below.map(|part| part as f32);
        let kind = drawing(
            rect([10., 8.], [40., 30.]),
            plain(color(red, green, blue, alpha)),
        );
        let items = grouped(Place::HERE, effects(vec![step]), vec![(Place::HERE, kind)]);
        let shown = finished(&mut painter, items, Quality::Finished);
        let bytes = shown[20 * SIZE[0] as usize + 20];
        let expected = change(expected, stored).map(|part| part * 255.);
        let off = (0..4).map(|part| (f64::from(bytes[part]) - expected[part]).abs());
        assert!(
            off.fold(0., f64::max) < 1.6,
            "{body}: {bytes:?}, not {expected:.1?}"
        );
    }
}

/// On a camera, points are in units of the frame, and past its edge the
/// outermost colors go on.
#[test]
fn a_look_on_a_camera_sees_its_edges_go_on() {
    let mut painter = painter();
    let ink = |alpha| Value::Color(Color { alpha, ..INK });
    let [x, y, wide] = numbers([21.4, 16.2, 9.3]);
    let shift = |by| look(SHIFT, &numbers(by), 0.);
    let same = |step: Effect| (step.clone(), step);
    // And what does the same in a group that goes on past those edges. It has an
    // end somewhere.
    for (step, in_a_group) in [
        same(shift([3., -2.])),
        same(shift([-14.5, 31.25])),
        same(shift([70., -55.])),
        (shift([-1e9, 1e9]), shift([-100., 90.])),
        same(look(FLIP, &numbers([60.]), 0.)),
        same(look(DOT, &[x, y, wide, ink(1.)], 0.)),
        // The frame is the box, so nothing can reach past it.
        same(look(FILL, &[ink(0.5)], 5.)),
    ] {
        for place in places() {
            for turned in [false, true] {
                // So little that all of it is as fine as the picture.
                let stripes = || stripes(140., turned);
                let camera = scene(EXTENT, stripes(), vec![step.clone()]);
                let shown = finished(&mut painter, placed(place, camera), Quality::Finished);
                let group = goes_on(place, EXTENT, stripes(), vec![in_a_group.clone()]);
                let group = finished(&mut painter, group, Quality::Finished);
                let (far, text) = farthest(&shown, &group);
                let off = shown.iter().flatten().zip(group.iter().flatten());
                let sum: f64 = off.map(|(a, b)| f64::from(a.abs_diff(*b))).sum();
                let mean = sum / (shown.len() * 4) as f64;
                // A turned edge has whole pixels along it, so what goes on there
                // can stand a part of one aside.
                let upright = ToPixels::scaled([1.; 2]).stand(&place).is_upright();
                let (most, much) = if upright { (10, 0.3) } else { (75, 1.5) };
                assert!(
                    far <= most && mean < much,
                    "{step:?} {place:?} {turned}: {mean:.2} {text}"
                );
            }
        }
    }
}

/// So does one that leaves everything as it is.
#[test]
fn a_look_on_a_camera_that_changes_nothing_changes_nothing() {
    let mut painter = painter();
    for seed in 0..6 {
        for place in places() {
            for extent in [EXTENT, [0.3, 40.], [47.7, 0.6]] {
                let mut inside = Random(9400 + seed).picture(seed % 2 == 0).scene();
                inside.extent = extent;
                inside.background = [None, Some(color(0.2, 0.4, 0.9, 0.7))][seed as usize % 3 / 2];
                let mut painted = |steps| {
                    inside.effects = steps;
                    let items = placed(place, Kind::Scene(Shared::new(inside.clone())));
                    finished(&mut painter, items, Quality::Finished)
                };
                let without = painted(hardly());
                for steps in [
                    vec![look(KEEP, &[], 0.)],
                    vec![look(READ, &[], 7.), look(KEEP, &[], 0.)],
                ] {
                    let shown = painted(steps);
                    let (count, _) = apart(&shown, &without);
                    let (far, text) = farthest(&shown, &without);
                    assert!(
                        count <= 2 && far <= 4,
                        "{seed} {place:?} {extent:?}: {text}"
                    );
                }
            }
        }
    }
}

/// How many pixels are off by more than one, and how far the worst one is.
fn apart(one: &[[u8; 4]], other: &[[u8; 4]]) -> (usize, u8) {
    let off = one.iter().zip(other).map(|(one, other)| {
        let parts = one.iter().zip(other).map(|(a, b)| a.abs_diff(*b));
        parts.max().unwrap_or(0)
    });
    let off: Vec<_> = off.filter(|&off| off > 1).collect();
    (off.len(), off.into_iter().max().unwrap_or(0))
}
