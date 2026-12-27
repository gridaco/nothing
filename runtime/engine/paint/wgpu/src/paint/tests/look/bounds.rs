//! The box around the picture that a look gets, as its function finds it under
//! `bounds`.
use super::*;

/// Green if the box is exactly this one, and red if it isn't.
const IS_IT: &str =
    "fn effect(p: vec2f, color: vec4f, left: f32, top: f32, width: f32, height: f32) -> vec4f {
    let is_it = all(bounds() == vec4f(left, top, width, height));
    return select(vec4f(1.0, 0.0, 0.0, 1.0), vec4f(0.0, 1.0, 0.0, 1.0), is_it);
}";

const QUALITIES: [Quality; 3] = [Quality::Draft, Quality::Finished, Quality::Exact];

fn is_it(bounds: [f32; 4], reach: f32) -> Effect {
    look(IS_IT, &numbers(bounds), reach)
}

/// All that a look paints has to be green, and there has to be something.
fn assert_green(shown: &[[u8; 4]], about: impl std::fmt::Debug) {
    let is_there = shown.contains(&[0, 255, 0, 255]);
    let wrong = shown.iter().find(|[red, _, blue, _]| red.max(blue) > &0);
    assert!(is_there && wrong.is_none(), "{about:?}: {wrong:?}");
}

/// Whatever the steps before it add counts, and its own reach doesn't.
#[test]
fn the_box_holds_all_that_came_before() {
    let blur = || Effect::Blur { sigma: 0.5 };
    let falls = || {
        Effect::DropShadow(Shadow {
            sigma: 0.25,
            offset: [5., -2.],
            color: color(0., 0., 0., 0.),
        })
    };
    let goes_on = |reach| look(KEEP, &[], reach);
    let mut painter = painter();
    for (before, [min, max]) in [
        (vec![], [[8., 4.], [40., 28.]]),
        (vec![blur()], [[6.5, 2.5], [41.5, 29.5]]),
        (vec![falls()], [[8., 1.25], [45.75, 28.]]),
        (vec![goes_on(3.)], [[5., 1.], [43., 31.]]),
        (
            vec![goes_on(1.), blur(), falls(), goes_on(0.25)],
            [[5.25, -1.5], [48.5, 30.75]],
        ),
    ] {
        let [left, top]: [f32; 2] = min;
        let bounds = [left, top, max[0] - left, max[1] - top];
        for reach in [0., 2.6] {
            let steps = [before.clone(), vec![is_it(bounds, reach)]].concat();
            for place in places() {
                for quality in QUALITIES {
                    let inside = thing([8., 4.], [40., 28.]);
                    let items = grouped(place, effects(steps.clone()), inside);
                    let shown = finished(&mut painter, items, quality);
                    assert_green(&shown, (&before, reach, place, quality));
                }
            }
        }
    }
}

/// On a camera it is the frame, wherever the scene stands and whatever its
/// steps add.
#[test]
fn on_a_camera_it_is_the_frame() {
    let mut painter = painter();
    let frame = |[width, height]: [f64; 2]| [0., 0., width as f32, height as f32];
    for before in [
        vec![],
        vec![Effect::Blur { sigma: 2. }, look(KEEP, &[], 5.)],
    ] {
        for reach in [0., 7.] {
            let steps = |extent| [before.clone(), vec![is_it(frame(extent), reach)]].concat();
            for quality in QUALITIES {
                for extent in [EXTENT, [47.7, 40.3]] {
                    for place in places() {
                        let camera = scene(extent, stripes(9., false), steps(extent));
                        let shown = finished(&mut painter, placed(place, camera), quality);
                        assert_green(&shown, (extent, place, quality));
                    }
                }
                // A picture shows its own scene at any size.
                for size in [SIZE, [168, 136], [21, 17]] {
                    let mut picture = Picture::of(size, stripes(9., true));
                    picture.scene.extent = [84., 68.];
                    picture.scene.effects = steps([84., 68.]);
                    let shown = paint(&mut painter, &picture, quality);
                    assert_green(&shown, (size, quality));
                }
            }
        }
    }
}

/// It never depends on how much of it is seen, or in how many parts.
#[test]
fn every_part_of_a_picture_finds_the_same_box() {
    let mut painter = painter();
    let inside = || thing([-60., -40.], [500., 200.]);
    let blur = Effect::Blur { sigma: 10. };
    let steps = vec![blur, is_it([-90., -70., 620., 300.], 12.)];
    let size = [360, 260];
    let on_a_group = Picture::of(size, grouped(moved(7., 3.), effects(steps), inside()));
    let without = grouped(Place::HERE, Group::default(), inside());
    let mut on_a_camera = Picture::of(size, without);
    on_a_camera.scene.effects = vec![is_it([0., 0., 360., 260.], 0.)];
    for picture in [on_a_group, on_a_camera] {
        for quality in [Quality::Draft, Quality::Finished] {
            assert_green(&paint(&mut painter, &picture, quality), quality);
            for parts in [2, 5] {
                let room = u64::from(size[0] * size[1]) / parts;
                let shown = squeezed(&mut painter, &picture, quality, room);
                assert_green(&bytes(&shown.unwrap()), (quality, parts));
            }
            for corner in [[90, 70], [1, 260], [1000, 55]] {
                let shown = painter.paint_corner(&picture, corner, quality, "test");
                assert_green(&bytes(&shown.unwrap()), (quality, corner));
            }
        }
    }
}

/// A shader is tried with the box that it has on the card. With another one, a
/// loop could end here and not there.
#[test]
fn a_look_is_tried_with_its_own_box() {
    let text = "fn effect(p: vec2f, color: vec4f, width: f32) -> vec4f {
        var sum = color;
        while bounds().z != width { sum += source(p + sum.xy); }
        return sum;
    }";
    let mut painter = painter();
    let picture = |step| {
        let steps = effects(vec![Effect::Blur { sigma: 0.5 }, step]);
        Picture::of(
            SIZE,
            grouped(moved(3., 2.), steps, thing([8., 4.], [40., 28.])),
        )
    };
    // First, that the card has the same box.
    let shown = picture(is_it([6.5, 2.5, 35., 27.], 4.));
    assert_green(&paint(&mut painter, &shown, Quality::Draft), "a green box");
    let mut tried = |width| {
        let picture = picture(look(text, &numbers([width]), 4.));
        let painted = painted(&mut painter, &picture, Quality::Draft);
        painted.map(|_| ()).map_err(|error| error.to_string())
    };
    assert_eq!(tried(35.), Ok(()));
    let error = tried(43.).unwrap_err();
    assert!(error.contains("`effect` takes too long at"), "{error}");
}

/// Something without any width has no box, so nothing is painted around it. If
/// only the numbers of a shader are too short for the width, the function finds
/// none, and whatever it makes of that is still a color.
#[test]
fn a_box_can_be_too_narrow_for_numbers() {
    let mut painter = painter();
    let mut painted = |width: f64, body: &str| {
        let text = format!("fn effect(p: vec2f, color: vec4f, ink: vec4f) -> vec4f {{ {body} }}");
        let narrow = Place {
            across: [width, 0., 0.],
            down: [0., 1., 0.],
        };
        let inside = vec![(narrow, drawing(rect([0.; 2], [1., 20.]), plain(INK)))];
        let step = look(&text, &[Value::Color(INK)], 8.);
        let items = grouped(moved(30., 20.), effects(vec![step]), inside);
        let shown = finished(&mut painter, items, Quality::Draft);
        shown.iter().any(|pixel| pixel[3] > 0)
    };
    assert_eq!(
        [0., 1e-60, 1.].map(|width| painted(width, "return ink;")),
        [false, true, true]
    );
    let is_none = "return ink * f32(bounds().z == 0.0 && bounds().w == 20.0);";
    assert_eq!(
        [1e-60, 1e-30].map(|width| painted(width, is_none)),
        [true, false]
    );
    // Devices differ in what they make of these, but none gives up.
    for body in [
        "return ink * ((p - bounds().xy) / bounds().zw).x;",
        "for (var x = 0.0; x < 1.0; x += 1.0 / bounds().z) { if x > 0.5 { return ink; } } return color;",
    ] {
        painted(1e-60, body);
    }
}
