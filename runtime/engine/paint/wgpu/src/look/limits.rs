//! What no shader needs, and what the program or a graphics card can't take.
//!
//! Whoever reads or translates a text goes one step deeper into its own stack
//! for everything that stands inside of something else, and a stack that is full
//! ends the program. Compilers of graphics cards have limits, too. WGSL leaves
//! all of them to its readers.
use super::words::{declared, words};
use wgpu::naga::{Module, Span, proc::Layouter};

/// So many bytes in a text.
const LONGEST: usize = 1 << 20;

/// So deep can things stand inside of each other. Metal takes 256 pairs of
/// brackets, and a translated text has one around every operator. A sum stands
/// inside of its last `+`, and all that follows an `else` stands inside of that.
const DEEPEST: usize = 240;
/// A pair of brackets counts twice, because there can be one more thing in it
/// that isn't counted, such as a `<`. An `else` needs as much of the stack.
const BRACKETS: usize = 2;

/// So many declarations outside of functions. One can need another, which needs
/// the next.
const MOST: usize = 1000;

/// So many bytes for the variables of a function, and for those outside of
/// functions. WGSL doesn't promise that a device has more.
const ROOM: u32 = 8192;

const TOO_DEEP: &str =
    "too much stands inside of each other here. Give a part of it a name of its own";

/// Where a text has too much in it, and why. This comes before anybody else
/// reads the text.
pub(super) fn in_text(text: &str) -> Result<(), (usize, String)> {
    if text.len() > LONGEST {
        let words = format!("a shader has {} MB at most", LONGEST >> 20);
        return Err((0, words));
    }
    if let Some((at, _)) = declared(text).nth(MOST) {
        return Err((at, format!("a shader declares {MOST} things at most")));
    }
    match too_deep(text) {
        Some(at) => Err((at, TOO_DEEP.to_owned())),
        None => Ok(()),
    }
}

/// How deep a statement goes, up to where we are in it.
#[derive(Clone, Copy, Default)]
struct Depth {
    /// Everything that holds the brackets it stands in, with them.
    around: usize,
    /// Everything in these brackets that can hold what came before it.
    here: usize,
    /// The deepest of the brackets in there.
    inside: usize,
}

/// Where a text goes deeper than [`DEEPEST`]. This can count something that only
/// stands beside another.
fn too_deep(text: &str) -> Option<usize> {
    let mut open = Vec::new();
    let mut depth = Depth::default();
    let mut is_number = false;
    let mut words = words(text).peekable();
    while let Some((at, word)) = words.next() {
        let mut is_over = matches!(word, "," | ";");
        match word {
            "(" | "[" | "{" => {
                // Whatever is read out of a list holds the list.
                depth.here += usize::from(word == "[");
                let around = depth.around + depth.here + BRACKETS;
                open.push(depth);
                depth = Depth {
                    around,
                    ..Depth::default()
                };
            }
            ")" | "]" | "}" => {
                let inside = depth.here + depth.inside + BRACKETS;
                depth = open.pop().unwrap_or_default();
                depth.inside = depth.inside.max(inside);
                let goes_on = words.peek().is_some_and(|(_, next)| *next == "else");
                is_over = word == "}" && !goes_on;
            }
            "else" => depth.here += BRACKETS,
            "+" | "-" | "*" | "/" | "%" | "&" | "|" | "^" | "!" | "~" => depth.here += 1,
            // A part of something, not of a number.
            "." if !is_number => depth.here += 1,
            _ => {}
        }
        if depth.around + depth.here + depth.inside > DEEPEST {
            return Some(at);
        }
        if is_over {
            (depth.here, depth.inside) = (0, 0);
        }
        is_number = word.starts_with(|first: char| first.is_ascii_digit());
    }
    None
}

/// Which variable takes too much room, together with those before it.
pub(super) fn in_variables(module: &Module) -> Result<(), (Span, String)> {
    let mut layouter = Layouter::default();
    // It only fails for types that WGSL doesn't have, and those are refused.
    if layouter.update(module.to_ctx()).is_err() {
        return Ok(());
    }
    let add = |taken: &mut u32, ty| {
        *taken = taken.saturating_add(layouter[ty].size);
        *taken > ROOM
    };
    let mut taken = 0;
    for (handle, variable) in module.global_variables.iter() {
        if add(&mut taken, variable.ty) {
            let words = format!("the variables outside of functions take {ROOM} bytes at most");
            return Err((module.global_variables.get_span(handle), words));
        }
    }
    for (_, function) in module.functions.iter() {
        let mut taken = 0;
        for (handle, variable) in function.local_variables.iter() {
            if add(&mut taken, variable.ty) {
                let words = format!("the variables of a function take {ROOM} bytes at most");
                return Err((function.local_variables.get_span(handle), words));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{look::Program, shader::own_shader, testing::device};
    use nothing_picture::{Shader, Shared};
    use std::{fmt::Write, thread};

    const HEAD: &str = "fn effect(p: vec2f, color: vec4f, x: f32) -> vec4f ";

    /// A text in which so many things stand inside of each other.
    fn nested(kind: &str, many: usize) -> String {
        let around = |open: &str, close: &str| {
            let (open, close) = (open.repeat(many), close.repeat(many));
            format!("{HEAD}{{ return color * {open}x{close}; }}")
        };
        let mut others = String::new();
        // Writing into a string always works.
        match kind {
            "sum" => around("", " + x"),
            "signs" => around("- ", ""),
            "brackets" => around("(", ")"),
            "calls" => around("abs(", ")"),
            "arguments" => around("min(x, ", ")"),
            "both" => around("abs(-(", "))"),
            "choices" => around("select(1.0, 2.0, 0.0 < ", ")"),
            "parts" => format!("{HEAD}{{ return color{}; }}", ".wzyx".repeat(many)),
            "lists" => format!(
                "{HEAD}{{ var a = array<i32, 2>(0, 1); return color * f32({}0{}); }}",
                "a[".repeat(many),
                "]".repeat(many)
            ),
            "blocks" => format!(
                "{HEAD}{{ {} return color * 2.0; {} return color; }}",
                "if x > 0.0 {".repeat(many),
                "}".repeat(many)
            ),
            "elses" => {
                for at in 0..many {
                    let _ = write!(others, " else if x < {at}.0 {{ return color * {at}.0; }}");
                }
                format!("{HEAD}{{ if x < 0.0 {{ return color; }}{others} return color; }}")
            }
            "functions" => {
                for at in 1..many {
                    let next = at + 1;
                    let _ = writeln!(others, "fn a{at}(x: f32) -> f32 {{ return a{next}(x); }}");
                }
                let last = format!("fn a{many}(x: f32) -> f32 {{ return x; }}");
                format!("{others}{last}{HEAD}{{ return color * a1(x); }}")
            }
            "constants" => {
                for at in 1..many {
                    let _ = writeln!(others, "const A{at} = A{} + 1.0;", at + 1);
                }
                format!("{others}const A{many} = 1.0;{HEAD}{{ return color * A1; }}")
            }
            _ => unreachable!(),
        }
    }

    /// Read a text, and make everything of it that a device runs.
    fn made(text: String) -> anyhow::Result<wgpu::ComputePipeline> {
        let once = "@group(0) @binding(0) var<storage, read_write> all: vec4f;
            @compute @workgroup_size(1) fn once() { all = effect(all.xy, all, all.z); }";
        let joined = format!("{text}\n{once}");
        let file = "looks/nested.wgsl".into();
        Program::read(Shared::new(Shader { file, text }))?;
        let (device, _) = device();
        let made = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &own_shader(device, "nested", &joined),
            entry_point: None,
            compilation_options: Default::default(),
            cache: None,
        });
        Ok(made)
    }

    /// Whatever these limits let through can be read and made, also by a thread
    /// that has no more stack than the first one on Windows. Others have twice
    /// that.
    #[test]
    fn nothing_deep_takes_the_stack() {
        let on_a_small_stack = |text: String| {
            let small = thread::Builder::new().stack_size(1 << 20);
            small.spawn(move || made(text)).unwrap().join().unwrap()
        };
        for kind in [
            "sum",
            "signs",
            "brackets",
            "calls",
            "arguments",
            "choices",
            "both",
            "parts",
            "lists",
            "blocks",
            "elses",
            "functions",
            "constants",
        ] {
            let fits = |many: &usize| in_text(&nested(kind, *many)).is_ok();
            let most = (1..=MOST).rev().find(fits).unwrap();
            assert!(most > 40, "{kind}: only {most}");
            on_a_small_stack(nested(kind, most)).unwrap_or_else(|error| {
                panic!("{most} {kind}: {error}");
            });
            for many in [most + 1, 100_000] {
                let error = on_a_small_stack(nested(kind, many)).unwrap_err();
                let error = error.to_string();
                let is_ours = error.contains(TOO_DEEP) || error.ends_with(" at most");
                assert!(is_ours, "{many} {kind}: {error}");
            }
        }
    }

    #[test]
    fn variables_get_no_more_than_every_device_has() {
        let read = |text: &str| {
            let text = format!("{text}{HEAD}{{ return color; }}");
            let file = "looks/mine.wgsl".into();
            Program::read(Shared::new(Shader { file, text })).map(|_| ())
        };
        let error = |text| read(text).unwrap_err().to_string();
        let fits = "var<private> a: array<vec4f, 512>;
            fn one() { var a: array<vec4f, 511>; var b: vec4f; }
            fn two() { var a: array<vec4f, 512>; }";
        read(fits).unwrap();
        assert_eq!(
            error("var<private> a: array<vec4f, 512>;\nvar<private> b: f32;\n"),
            "looks/mine.wgsl:2:1: the variables outside of functions take 8192 bytes at most"
        );
        assert_eq!(
            error("fn one() {\n var a: array<vec4f, 512>;\n var b: bool;\n}\n"),
            "looks/mine.wgsl:3:2: the variables of a function take 8192 bytes at most"
        );
    }
}
