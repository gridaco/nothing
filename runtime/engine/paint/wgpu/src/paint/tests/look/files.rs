//! What an author can write in a file, and what happens if something is wrong
//! with it.
use super::*;
use std::sync::Arc;
use wgpu::Backend;

/// A box with a look on it, and a second one beside it.
fn boxes(text: &str, alpha: f32) -> Picture {
    let mut items = grouped(
        Place::HERE,
        effects(vec![look(text, &[], 0.)]),
        vec![
            (
                Place::HERE,
                drawing(rect([2., 2.], [12., 12.]), plain(color(1., 0., 0., alpha))),
            ),
            (
                Place::HERE,
                drawing(rect([14., 2.], [24., 12.]), plain(color(0., 0., 1., 1.))),
            ),
        ],
    );
    items.push(
        Place::HERE,
        drawing(rect([26., 2.], [36., 12.]), plain(color(0., 1., 0., 1.))),
    );
    Picture::of([40, 14], items)
}

fn refused(painter: &mut Painter, text: &str) -> String {
    let painted = painted(painter, &boxes(text, 1.), Quality::Draft);
    painted.expect_err(text).to_string()
}

/// A mistake is told every time, and nothing else is harmed by it.
#[test]
fn a_mistake_names_the_file_and_the_line() {
    let mut painter = painter();
    let wrong = "fn effect(p: vec2f, color: vec4f) -> vec4f {\n    return colour;\n}";
    let words = "looks/mine.wgsl:2:12: no definition in scope for identifier: `colour`";
    for _ in 0..2 {
        assert_eq!(refused(&mut painter, wrong), words);
        let painted = paint(&mut painter, &boxes(KEEP, 1.), Quality::Draft);
        assert_eq!(painted[40 * 5 + 5], [255, 0, 0, 255]);
    }
}

/// Some cards can't run what has no mistake in it. That is told like a mistake
/// in the file. The card goes on working.
#[test]
fn a_card_can_refuse_a_shader() {
    let text = "struct Part { much: f32, turn: mat2x2f }
        const PART = Part(1.0, mat2x2f(1.0, 0.0, 0.0, 1.0));
        fn effect(p: vec2f, color: vec4f) -> vec4f {
            return color * PART.much * (PART.turn * vec2f(1.0)).x;
        }";
    let mut painter = painter();
    let backend = device().0.adapter_info().backend;
    for _ in 0..2 {
        match painted(&mut painter, &boxes(text, 1.), Quality::Draft) {
            Err(error) => {
                // None of what it says about our part.
                let words = "looks/mine.wgsl: there is no mistake in it, but the graphics card \
                             refuses it: cannot have global constructors";
                assert!(error.to_string().starts_with(words), "{error}");
            }
            Ok(_) => assert_ne!(backend, Backend::Metal, "this one can't"),
        }
        let painted = paint(&mut painter, &boxes(KEEP, 1.), Quality::Draft);
        assert_eq!(painted[40 * 5 + 5], [255, 0, 0, 255]);
    }
}

/// Not every card takes every list outside of functions. Whoever writes one in a
/// function never has to know that.
#[test]
fn a_card_takes_every_list_in_a_function() {
    let mut painter = painter();
    for (list, part) in [
        ("array(0.25, 0.5, 0.75)", "[1 + i]"),
        ("array(vec3f(0.25), vec3f(0.5, 0.75, 1.0))", "[i][i]"),
        ("array(vec4f(), vec4f(0.75), vec4f(1.0))", "[i].w"),
        ("array(array(0.25, 0.75), array(0.5, 1.0))", "[1 - i][i]"),
        (
            "array(Stop(0.25, vec4f()), Stop(0.5, vec4f(0.75)))",
            "[i].ink.y",
        ),
        (
            "array(mat3x3f(), mat3x3f(vec3f(), vec3f(0.75), vec3f()))",
            "[i][i].z",
        ),
        (
            "array(Turned(), Turned(0.5, mat2x2f(0.0, 0.25, 0.5, 0.75)))",
            "[i].turn[i].y",
        ),
        (
            "array(Row(), Row(0.5, vec3f(0.25, 0.75, 1.0), 0.0))",
            "[i].row[i]",
        ),
    ] {
        for word in ["let", "var"] {
            let text = format!(
                "struct Stop {{ at: f32, ink: vec4f }}
                 struct Turned {{ much: f32, turn: mat2x2f }}
                 struct Row {{ much: f32, row: vec3f, more: f32 }}
                 fn effect(p: vec2f, color: vec4f) -> vec4f {{
                     let i = i32(color.a);
                     {word} list = {list};
                     return color * list{part};
                 }}"
            );
            let painted = paint(&mut painter, &boxes(&text, 1.), Quality::Draft);
            let shown = painted[40 * 5 + 5];
            assert_eq!(shown, [191, 0, 0, 191], "{word} {list}");
        }
    }
}

#[test]
fn a_look_that_takes_too_long_never_gets_to_the_card() {
    let mut painter = painter();
    let text = |inside: &str| {
        format!(
            "fn effect(p: vec2f, color: vec4f) -> vec4f {{ var sum = color; {inside} return sum; }}"
        )
    };
    let endless = "loop { sum += color; if sum.a < -1.0 { break; } }";
    let error = refused(&mut painter, &text(endless));
    assert_eq!(
        error,
        "looks/mine.wgsl:1:4: `effect` takes too long at (13, 7). Maybe a loop in it never ends"
    );
    let long = "for (var at = 0; at < 3000; at++) { sum += source(p + f32(at)); }";
    let error = refused(&mut painter, &text(long));
    let words = "looks/mine.wgsl:1:4: `effect` takes too long. For one point it reads the \
                 picture 3000 times";
    assert!(error.starts_with(words), "{error}");
}

/// Nobody tries every point. If a loop has no end only at some, each of their
/// pixels still has one, all others are there, and the picture fails.
#[test]
fn a_loop_without_an_end_ends_in_its_pixels() {
    if is_software(&device().0) {
        ends_in_its_pixels();
    }
}

#[test]
#[ignore = "whoever breaks what this is about keeps the graphics card from everybody else"]
fn a_card_ends_a_loop_without_an_end() {
    ends_in_its_pixels();
}

fn ends_in_its_pixels() {
    let text = |ends: &str| {
        format!(
            "fn effect(p: vec2f, color: vec4f) -> vec4f {{
                var sum = color;
                if all(p > vec2f(3.0)) && all(p < vec2f(5.0)) {{
                    loop {{
                        sum += source(p + sum.xy);
                        if {ends} {{ break; }}
                    }}
                }}
                return color;
            }}"
        )
    };
    let mut painter = painter();
    for quality in [Quality::Draft, Quality::Finished] {
        let endless = boxes(&text("sum.a < -1.0"), 1.);
        let shown = bytes(&painted(&mut painter, &endless, quality).unwrap());
        let at = |x: usize, y: usize| shown[40 * y + x];
        assert_eq!([at(3, 3), at(4, 4)], [[0; 4]; 2]);
        assert_eq!([at(2, 3), at(5, 4)], [[255, 0, 0, 255]; 2]);
        assert_eq!(at(18, 5), [0, 0, 255, 255]);
        assert_eq!(at(30, 5), [0, 255, 0, 255]);
        let error = painter.finished().unwrap_err();
        assert_eq!(
            error.to_string(),
            "looks/mine.wgsl:1:4: `effect` takes too long at (3.5, 3.5). Maybe a loop in it \
             never ends"
        );
        // It is told once, and the next picture is fine.
        painter.finished().unwrap();
        paint(&mut painter, &boxes(&text("sum.a > 1.0"), 1.), quality);
    }
}

/// A shader stays ready for a while after it was shown.
#[test]
fn a_shader_that_nobody_shows_goes() {
    let mut painter = painter();
    let shader = Shared::new(Shader {
        file: "looks/mine.wgsl".into(),
        text: KEEP.to_owned(),
    });
    let is_there = Arc::downgrade(shader.arc());
    let picture = |steps| {
        let group = grouped(Place::HERE, effects(steps), thing([1.; 2], [7.; 2]));
        Picture::of([8; 2], group)
    };
    let look = Look::new(shader, Vec::new(), 0.);
    let with = picture(vec![Effect::Look(look)]);
    let without = picture(Vec::new());
    let mut paint = |picture: &Picture, times| {
        for _ in 0..times {
            self::paint(&mut painter, picture, Quality::Draft);
        }
    };
    paint(&with, 1);
    paint(&without, 100);
    // From here it counts anew.
    paint(&with, 1);
    drop(with);
    paint(&without, 100);
    assert!(is_there.upgrade().is_some());
    paint(&without, 30);
    assert!(is_there.upgrade().is_none());
}

/// Names of ours that an author can have as well, and their own things outside
/// of functions.
#[test]
fn an_author_can_use_any_name() {
    let text = "struct Look { about: vec4f, spot: vec2f }
        struct Work { left: f32 }
        const FADE = 0.5;
        const TURN = mat2x2f(0.8, 0.6, -0.6, 0.8);
        const WAYS = array(vec2f(1.0, 0.0), vec2f(0.0, 1.0));
        var<private> look: f32 = 0.25;
        var<private> left: vec2f;
        var<private> about: Look;
        fn nearby(q: vec2f) -> vec4f { left += q; return source(q) * FADE; }
        fn average(here: vec4f, there: vec4f) -> vec4f { return (here + there) / 2.0; }
        fn begin() { look *= 2.0; about.spot = left; }
        fn asked(work: Work) -> f32 { return work.left * look; }
        fn effect(p: vec2f, color: vec4f) -> vec4f {
            begin();
            for (var at = 0; at < 2; at++) { left += TURN * WAYS[at]; }
            return average(nearby(p), color * asked(Work(1.0))) * 2.0 + about.about;
        }";
    let shown = paint(&mut painter(), &boxes(text, 1.), Quality::Finished);
    // Half of it as light, and another half.
    assert_eq!(shown[40 * 5 + 5], [255, 0, 0, 255]);
    assert_eq!(shown[40 * 5 + 18], [0, 0, 255, 255]);
}
