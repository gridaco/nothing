//! What an author can write in a file, and what happens if something is wrong
//! with it.
use super::*;
use std::{fmt::Write as _, sync::Arc};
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
    // Metal knows this name already.
    let text = "fn simd(x: f32) -> f32 { return x; }
        fn effect(p: vec2f, color: vec4f) -> vec4f { return color * simd(1.0); }";
    let mut painter = painter();
    let backend = device().0.adapter_info().backend;
    for _ in 0..2 {
        match painted(&mut painter, &boxes(text, 1.), Quality::Draft) {
            Err(error) => {
                // None of what it says about our part.
                let words = "looks/mine.wgsl: there is no mistake in it, but the graphics card \
                             refuses it: redefinition of 'simd'";
                assert!(error.to_string().starts_with(words), "{error}");
            }
            Ok(_) => assert_ne!(backend, Backend::Metal, "this one can't"),
        }
        let painted = paint(&mut painter, &boxes(KEEP, 1.), Quality::Draft);
        assert_eq!(painted[40 * 5 + 5], [255, 0, 0, 255]);
    }
}

/// Not every card can have every list outside of functions. Whoever writes one
/// never has to know that.
#[test]
fn a_card_takes_every_list() {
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
        ("Turned(0.75, mat2x2f())", ".much"),
        (
            "array(Row(), Row(0.5, vec3f(0.25, 0.75, 1.0), 0.0))",
            "[i].row[i]",
        ),
        (
            "array(Tight(vec3f(0.5), 0.25, vec2f(), 0.75), Tight())",
            "[1 - i].end",
        ),
        // Metal would mix these up, and not say so.
        (
            "array(Leaf(Sides(false, true), 0.25), Leaf(Sides(true, false), 0.75))",
            "[i].size",
        ),
    ] {
        let part = &part;
        for (outside, inside) in [
            ("", format!("let list = {list};")),
            ("", format!("var list = {list};")),
            (
                &*format!("const LIST = {list};"),
                "let list = LIST;".to_owned(),
            ),
        ] {
            let text = format!(
                "struct Stop {{ at: f32, ink: vec4f }}
                 struct Turned {{ much: f32, turn: mat2x2f }}
                 struct Row {{ much: f32, row: vec3f, more: f32 }}
                 struct Tight {{ row: vec3f, more: f32, two: vec2f, end: f32 }}
                 struct Sides {{ left: bool, right: bool }}
                 struct Leaf {{ sides: Sides, size: f32 }}
                 {outside}
                 fn effect(p: vec2f, color: vec4f) -> vec4f {{
                     let i = i32(color.a);
                     {inside}
                     return color * list{part};
                 }}"
            );
            let painted = paint(&mut painter, &boxes(&text, 1.), Quality::Draft);
            let shown = painted[40 * 5 + 5];
            assert_eq!(shown, [191, 0, 0, 191], "{outside} {inside}");
        }
    }
}

/// Direct3D places a matrix with two rows differently in a structure. Whoever
/// puts a list of them into one never has to know that.
#[test]
fn a_card_takes_small_matrices() {
    let shared =
        "struct Turns { much: f32, all: array<mat2x2f, 2>, rows: array<array<mat3x2f, 1>, 2> }
         struct Both { turns: array<Turns, 2>, end: f32 }
         struct Turned { much: f32, turn: mat3x2f }
         const KEPT = Turns(
             0.5,
             array(mat2x2f(1.0, 0.0, 0.0, 0.0), mat2x2f(0.0, 0.25, 0.5, 0.75)),
             array(array(mat3x2f()), array(mat3x2f(0.0, 0.25, 0.5, 0.0, 0.75, 1.0))),
         );
         const TURN = mat3x2f(0.0, 0.25, 0.5, 0.0, 0.5, 0.75);
         var<private> own: Turned;
         fn give(much: f32) -> Turns { var turns = KEPT; turns.much = much; return turns; }
         fn last(turn: mat2x2f) -> f32 { return turn[1].y; }
         fn taken(turns: Turns, i: i32) -> f32 { return last(turns.all[i]); }
         fn second(all: array<mat2x2f, 2>) -> f32 { return last(all[1]); }
         fn turn(all: ptr<function, Turned>) { (*all).turn = TURN; }";
    let bodies = [
        "return last(give(1.0).all[i]);",
        "return taken(KEPT, i);",
        "return second(give(1.0).all);",
        "let all = give(1.0).all; return (all[i] * vec2f(0.0, 1.0)).y;",
        "let more = Turns(0.5, give(1.0).all, KEPT.rows); return last(more.all[i]);",
        "let both = Both(array(KEPT, give(1.0)), 1.0); return last(both.turns[i].all[i]);",
        "let rows = give(1.0).rows; return (rows[i][0] * vec3f(0.0, 0.0, 1.0)).x;",
        "var sum = 0.0;
         for (var k = 0; k < 2; k++) { let now = give(f32(k)); sum += now.much * last(now.all[k]); }
         return sum;",
        "if i > 0 { let now = give(1.0); return last(now.all[i]) * now.all[0][0].x; } return 0.0;",
        "var all: Turned; all.turn = TURN; return all.turn[2].y;",
        "var all: Turned; all.turn = TURN; all.turn *= f32(i); return all.turn[2].y;",
        "var all: Turned; turn(&all); return all.turn[2].y;",
        "own.turn = TURN; return own.turn[2].y;",
        "var all = array(Turned(), Turned()); all[i].turn = TURN; return all[1].turn[2].y;",
        // Past the end is the last one.
        "var all = KEPT; return all.all[1][i + 5].y;",
        "var all = KEPT; return all.all[1][-i].y;",
        "var all = KEPT; all.rows[1][0][i + 5] *= 0.75; return all.rows[1][0][2].y;",
        "var all = KEPT; all.all[1][i + 5].x = 7.0; return all.all[1][1].y;",
    ];
    assert_shown(shared, &bodies);
}

/// Each body of a function gives three quarters if its `i` is one, and the card
/// has to say so, too.
fn assert_shown(shared: &str, bodies: &[&str]) {
    let mut painter = painter();
    let mut wrong = String::new();
    for body in bodies {
        let text = format!(
            "{shared}
             fn shown(i: i32) -> f32 {{ {body} }}
             fn effect(p: vec2f, color: vec4f) -> vec4f {{ return color * shown(i32(color.a)); }}"
        );
        let shown = painted(&mut painter, &boxes(&text, 1.), Quality::Draft);
        let shown = shown.map(|it| bytes(&it)[40 * 5 + 5]);
        if !matches!(shown, Ok([191, 0, 0, 191])) {
            let _ = writeln!(wrong, "{body}\n  {shown:?}");
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

/// Direct3D can't write into a vector, a matrix or a list in a structure by index.
/// Whoever does so never has to know that.
#[test]
fn a_card_writes_by_index() {
    let shared =
        "struct Kept { ink: vec4f, turn: mat3x2f, turns: array<mat2x2f, 2>, list: array<f32, 3> }
         struct Both { much: f32, all: array<Kept, 2> }
         struct Long { much: f32, list: array<vec4f, 192> }
         var<private> kept: array<vec3f, 2>;
         var<private> own: Kept;
         var<private> begun = Row(0.5, array(0.0, 0.5, 0.25));
         struct Row { much: f32, list: array<f32, 3> }
         fn more(row: ptr<function, Row>, i: i32) -> Row {
             let same = row; fill_row(same, i); let before = *same; (*same).much = 1.0; return before;
         }
         fn fill_row(row: ptr<function, Row>, i: i32) { (*row).list[i] += (*row).list[i + 1]; }
         fn last(row: Row) -> f32 { return row.list[2]; }
         fn put(ink: ptr<function, vec4f>, i: i32, much: f32) { (*ink)[i] = much; }
         fn fill(all: ptr<function, Kept>, i: i32, much: f32) { (*all).list[i] = much; }";
    let bodies = [
        "var ink = vec4f(); ink[i] = 0.75; return ink.y - ink.x;",
        "var ink = vec4f(0.5); ink[i] += 0.25; return ink.y;",
        "var on = vec3<bool>(); on[i] = true; return select(0.0, 0.75, on.y && !on.z);",
        "var turn = mat3x3f(); turn[i] = vec3f(0.0, 0.75, 1.0); return turn[1].y - turn[2].z;",
        "var turn = mat2x3f(); turn[i][i] = 0.75; return turn[1].y - turn[0].y;",
        "var turn = mat4x4f(); turn[1][i] = 0.75; return turn[1].y - turn[1].x;",
        "var turn = mat3x2f(); turn[i].y = 0.75; return turn[1].y - turn[1].x;",
        "var rows = array(vec3f(), vec3f()); rows[i][i] = 0.75; return rows[1].y - rows[0].y;",
        "var all: Kept; all.ink[i] = 0.75; return all.ink.y - all.ink.w;",
        "var all: Kept; all.turns[i][i] = vec2f(0.0, 0.75); return all.turns[1][1].y;",
        "var all: Kept; all.turns[i][i][i] = 0.75; return all.turns[1][1].y - all.turns[1][0].y;",
        "var all: Kept; all.turns[i] = mat2x2f(0.0, 0.0, 0.0, 0.75); return all.turns[1][1].y;",
        "var all: Kept; all.turn[i] = vec2f(0.75); all.turn[i][0] = 0.0; return all.turn[1].y;",
        "var all: Kept; fill(&all, i, 0.75); return all.list[1] - all.list[0];",
        "own.list[i] = 0.75; return own.list[1] - own.list[0];",
        "own.turns[i][i] = vec2f(0.0, 0.75); return own.turns[1][1].y;",
        "var both: Both; both.all[i].list[i] = 0.75; return both.all[1].list[1];",
        "begun.list[i] += begun.list[i + 1]; return begun.list[1];",
        "var row = Row(0.5, array(0.0, 0.5, 0.25)); let before = row; row.list[i] = 0.5 + last(row);
         return row.list[1] * before.list[1] * 2.0;",
        "var row = begun; let before = more(&row, i); return before.list[1] * row.much;",
        "var row = begun; var other = row; other.list[i] = 0.25; row = other; other = Row();
         return row.list[1] + row.list[2] + begun.list[2] + other.much;",
        "var all = array(Kept(), Kept()); all[i].list[i] = 0.75;
         return all[1].list[1] - all[0].list[1];",
        "var all = array(Kept(), Kept()); all[i].ink[i] = 0.75; return all[1].ink.y;",
        "var all = array(Kept(), Kept()); all[i].turns[i][i].y = 0.75;
         return all[1].turns[1][1].y;",
        "var all = array(Kept(), Kept()); all[1].turns[i][i].y = 0.75;
         return all[1].turns[1][1].y;",
        "var turns = array(mat2x2f(), mat2x2f()); turns[i][i] = vec2f(0.0, 0.75);
         return turns[1][1].y;",
        "var turns = array(mat3x3f(), mat3x3f()); turns[i][i][i] = 0.75; return turns[1][1].y;",
        "var rows = array(array(0.0, 0.0), array(0.0, 0.0)); rows[i][i] = 0.75;
         return rows[1][1] - rows[0][1];",
        "var ink = vec4f(); put(&ink, i, 0.75); return ink.y - ink.w;",
        "kept[i][i + 1] = 0.75; return kept[1].z - kept[0].z;",
        // Past the end is the last one.
        "var ink = vec3f(); ink[i + 5] = 0.75; return ink.z - ink.y;",
        "var ink = vec3f(); ink[-i] = 0.75; return ink.z - ink.x;",
        // The index and the value are the ones from before.
        "var at = vec2i(i, 0); at[at.x] = 1; at[at.y] = 7; return f32(at.y) * 0.75 / 7.0;",
        "var turn = mat2x2f(); var k = i; let one = &turn[k]; k = 0; (*one)[1] = 0.75;
         return turn[1].y - turn[0].y;",
        "var ink = vec4f(0.0, 0.75, 0.0, 0.0); ink[i - 1] = ink[i]; ink[i] = 0.0; return ink.x;",
        "var sum = vec3f();
         for (var k = 0; k < 3; k++) { if k == i { continue; } sum[k] = 0.375; }
         return sum.x + sum.z - sum.y;",
        "var all: Kept;
         for (var k = 0; k < 2; k++) { all.list[k] = 0.25 + 0.5 * f32(k); all.ink[k] = 1.0; }
         return all.list[i] * all.ink[i];",
        // How often is only known on the card.
        "var list = array(0.0, 0.0, 0.0);
         for (var k = 0; k <= i; k++) { list[k] = 0.75 * f32(k); }
         return list[1];",
        "var all: Kept; for (var k = 0; k <= i; k++) { all.list[k] = 0.75 * f32(k); }
         return all.list[1];",
        "var all: Kept; for (var k = 0; k <= i; k++) { all.turns[k][k].y = 0.75; }
         return all.turns[1][1].y;",
        "var all: Long; for (var k = 0; k < 192; k++) { all.list[k].x = f32(k) / 192.0; }
         return all.list[143 + i].x;",
        "var ink = vec4f();
         switch i { case 1: { ink[i] = 0.75; } default: { ink[i + 1] = 0.5; } }
         return ink.y - ink.z;",
    ];
    assert_shown(shared, &bodies);
}

/// An `alias` is only another name for a type, also if two stand for the same.
#[test]
fn a_type_can_have_several_names() {
    let text = "alias Row = array<f32, 2>;
        alias Line = array<f32, 2>;
        alias Rows = array<Row, 2>;
        alias Ink = vec4f;
        struct Kept { row: Row }
        const ROW: Row = array(0.25, 0.75);
        const PLAIN = array(0.25, 0.75);
        const ROWS: Rows = array(array(0.0, 0.0), array(0.25, 0.75));
        var<private> mine: Row = array(0.0, 0.75);
        fn give(x: f32) -> Row { return array(0.25, x); }
        fn put(row: ptr<function, Row>, x: f32) { (*row)[1] = x; }
        fn least(row: Row, other: Line) -> f32 { return min(row[1], other[1]); }
        fn effect(p: vec2f, color: vec4f) -> Ink {
            let i = i32(color.a);
            let much = 0.75 * color.a;
            var row: Row = array(0.25, 0.0);
            put(&row, much);
            var line: Line;
            line = array(0.25, much);
            var other: Line = Row(0.25, much);
            let kept = Kept(array(0.25, much));
            var low = min(least(ROW, PLAIN), least(give(much), kept.row));
            low = min(low, least(row, line));
            low = min(low, min(ROWS[i][i], ROW[i]));
            return color * min(low, min(mine[i], other[i]));
        }";
    let shown = paint(&mut painter(), &boxes(text, 1.), Quality::Draft);
    assert_eq!(shown[40 * 5 + 5], [191, 0, 0, 191]);
}

/// Metal loses some lists that become a part of something else, and stores some
/// numbers that it shouldn't. It never says so.
#[test]
fn a_copied_list_keeps_its_numbers() {
    let mut painter = painter();
    let long = format!(
        "array(Long(), Long({}), Long())",
        "vec4f(0.75), ".repeat(12)
    );
    let mut wrong = Vec::new();
    let many = format!("array({})", "0.5, ".repeat(64));
    for (list, copied, part) in [
        (
            "array(Stop(), Stop(vec2f(0.75), vec4f(), 0.5), Stop(), Stop())",
            "var all = array<array<Stop, 4>, 3>(); all[2] = LIST;",
            "all[2][i].at.x",
        ),
        (
            "Mark(vec4f(0.75), 0.5)",
            "var all = array(Mark(vec4f(0.5, 0.5, p.x * 0.0, 0.5), 0.5), LIST);",
            "all[i].ink.y",
        ),
        (
            "array(0.5, 0.75)",
            "let rest = Leaf(Pair()); let all = array(Leaf(Pair(LIST, Sides())), rest);",
            "all[(i + 3) % 2].pair.sizes[i]",
        ),
        (
            "array(array(Weight(), Weight()), array(Weight(), Weight(0.75)))",
            "let first = LIST; var all = first;",
            "all[i][i].much",
        ),
        (
            &long,
            "let rows = LIST; var all: array<Long, 3>; all[2] = rows[i];",
            "all[2][i + 5].x",
        ),
        (
            "Grid(Four(), Four(), Four(), Four(0.0, 0.0, 0.0, 0.75))",
            "var all: array<Grid, 2>; all[1] = LIST;",
            "all[1][i + 2][i + 2]",
        ),
        (
            "Four(0.5, 0.75, 0.5, 0.5)",
            &format!(
                "var more = {many}; more[i] += p.x;
                 var few = LIST; if color.a < 0.5 {{ few = Four(0.1, 0.2, 0.3, 0.4); }}"
            ),
            "(few[i] + more[i + 20] * 0.0001)",
        ),
    ] {
        for (outside, list) in [("", list), (&*format!("const LIST = {list};"), "LIST")] {
            let text = format!(
                "alias Long = array<vec4f, 12>;
                 alias Four = array<f32, 4>;
                 alias Grid = array<Four, 4>;
                 struct Weight {{ much: f32 }}
                 struct Stop {{ at: vec2f, ink: vec4f, much: f32 }}
                 struct Mark {{ ink: vec4f, much: f32 }}
                 struct Sides {{ much: f32, left: vec3<bool>, right: vec3<bool>, at: vec2f }}
                 struct Pair {{ sizes: array<f32, 2>, sides: Sides }}
                 struct Leaf {{ pair: Pair }}
                 {outside}
                 fn effect(p: vec2f, color: vec4f) -> vec4f {{
                     let i = i32(color.a);
                     {}
                     return color * {part};
                 }}",
                copied.replace("LIST", list)
            );
            let painted = paint(&mut painter, &boxes(&text, 1.), Quality::Draft);
            let shown = painted[40 * 5 + 5];
            if shown != [191, 0, 0, 191] {
                wrong.push(format!("{shown:?} {} {copied}", !outside.is_empty()));
            }
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
}

/// Metal mixes up lists of `bool` in some places, and never says so.
#[test]
fn letters_come_out_as_they_are_written() {
    let letters = [[".###.", "#...#", "#####"], ["#.#..", ".#.##", "....#"]];
    let row = |row: &str| {
        let row = row
            .chars()
            .map(|it| if it == '#' { "true, " } else { "false, " });
        format!("array({}), ", row.collect::<String>())
    };
    let letter = |rows: [&str; 3]| rows.map(row).concat();
    let [first, second] = letters.map(letter);
    let mut painter = painter();
    for (list, part) in [
        (
            format!("array(array({first}), array({second}))"),
            "[at.x / 5][at.y][at.x % 5]",
        ),
        (
            format!("array(Letter(array({first}), 0.5), Letter(array({second}), 1.0))"),
            "[at.x / 5].rows[at.y][at.x % 5]",
        ),
    ] {
        for (outside, inside) in [
            (format!("const LETTERS = {list};"), String::new()),
            (format!("var<private> LETTERS = {list};"), String::new()),
            (String::new(), format!("let LETTERS = {list};")),
        ] {
            let text = format!(
                "struct Letter {{ rows: array<array<bool, 5>, 3>, wide: f32 }}
                 {outside}
                 fn effect(p: vec2f, color: vec4f) -> vec4f {{
                     let at = vec2i(p) - 2;
                     if any(at != clamp(at, vec2i(), vec2i(9, 2))) {{ return vec4f(); }}
                     {inside}
                     return color * f32(LETTERS{part});
                 }}"
            );
            let painted = paint(&mut painter, &boxes(&text, 1.), Quality::Draft);
            let rows = [0, 1, 2].map(|y| {
                let row = &painted[40 * (y + 2) + 2..][..10];
                let row = row.iter().map(|pixel| if pixel[3] > 0 { '#' } else { '.' });
                row.collect::<String>()
            });
            let written = [0, 1, 2].map(|y| letters.map(|letter| letter[y]).concat());
            assert_eq!(rows, written, "{outside}{inside}");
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
        // The name of the picture stands in front.
        assert_eq!(
            format!("{error:#}"),
            "test: looks/mine.wgsl:1:4: `effect` takes too long at (3.5, 3.5). Maybe a loop in \
             it never ends"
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
