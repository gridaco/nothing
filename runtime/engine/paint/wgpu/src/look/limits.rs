//! What no shader needs, and what the program or a graphics card can't take.
//!
//! Whoever reads or translates a text goes one step deeper into its own stack
//! for everything that stands inside of something else, and a stack that is full
//! ends the program. Compilers of graphics cards have limits, too. WGSL leaves
//! all of them to its readers.
use super::{
    contract::Found,
    is_held, is_written_out,
    numbers::Numbers,
    statements,
    words::{declared, words},
};
use std::{collections::HashMap, ops::Range};
use wgpu::naga::{
    Expression, Function, Handle, Module, Span, Statement, Type, TypeInner, proc::Layouter,
    valid::ModuleInfo,
};

/// So many bytes in a text.
pub const LONGEST: usize = 1 << 20;

/// So deep can things stand inside of each other. Metal takes 256 pairs of
/// brackets, and a translated text has one around every operator. A sum stands
/// inside of its last `+`, and all that follows an `else` stands inside of that.
const DEEPEST: usize = 240;
/// A pair of brackets counts twice, because it needs more of the stack. So does
/// an `else`, and so do the angle brackets of a type.
const BRACKETS: usize = 2;

/// So many declarations outside of functions. One can need another, which needs
/// the next.
const MOST: usize = 1000;

/// So many numbers do all constants outside of functions have together. A
/// constant is written out wherever something names it, and counts again there.
/// So one that names another twice has twice as many.
const NUMBERS: u32 = 1 << 18;

/// So many bytes for the variables of a function, and for those outside of
/// functions. WGSL doesn't promise that a device has more.
const ROOM: u32 = 8192;

/// So many expressions and statements, with those of the functions that one
/// calls. A compiler writes a function wherever it is called, which takes it
/// some seconds for this much. A few functions that call each other twice would
/// keep it busy for hours.
const LARGEST: u32 = 1 << 18;

/// So many more for each number of a vector or a matrix in which one is written by
/// index, see [`super::link::by_index`].
const AROUND: u32 = 12;

/// So many bytes for all constants, also for lists in functions that never
/// change. Whoever runs a shader without a card works them out for each picture.
const CONSTANTS: u32 = 1 << 18;

/// So many bytes for all lists that a function holds, with those of the functions
/// that it calls. WGSL lets it build one of 2047 colors, which fits. Each pixel
/// holds them, and at eight times as much a graphics card gives up at once. Its
/// compiler takes some seconds for this much.
const LISTS: u32 = 1 << 15;

const TOO_DEEP: &str =
    "too much stands inside of each other here. Give a part of it a name of its own";

/// Where a text has too much in it, and why. This comes before anybody else
/// reads the text.
pub(super) fn in_text(text: &str) -> Result<(), (usize, String)> {
    if text.len() > LONGEST {
        let words = format!("a shader has {} MB at most", LONGEST >> 20);
        return Err((0, words));
    }
    if let Some(last) = declared(text).nth(MOST) {
        return Err((last.at, format!("a shader declares {MOST} things at most")));
    }
    if let Some(at) = too_deep(text) {
        return Err((at, TOO_DEEP.to_owned()));
    }
    if let Some(at) = too_many(text) {
        let words = format!("a shader takes {NUMBERS} numbers from its constants at most");
        return Err((at, words));
    }
    Ok(())
}

/// How deep a statement goes, up to where we are in it.
#[derive(Clone, Copy, Default)]
struct Depth {
    /// Everything that holds the brackets it stands in, with them.
    around: usize,
    /// Everything in these brackets that can hold what came before it.
    here: usize,
    /// As much of that as counts for each `else`.
    elses: usize,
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
                match word {
                    // Whatever is read out of a list holds the list.
                    "[" => depth.here += 1,
                    // A condition doesn't hold what it is for.
                    "{" => depth.here = depth.elses,
                    _ => {}
                }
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
            "else" => {
                depth.here += BRACKETS;
                depth.elses += BRACKETS;
            }
            "<" => depth.here += BRACKETS,
            "+" | "-" | "*" | "/" | "%" | "&" | "|" | "^" | "!" | "~" | "=" | ">" => {
                depth.here += 1;
            }
            // A part of something, not of a number.
            "." if !is_number => depth.here += 1,
            _ => {}
        }
        if depth.around + depth.here + depth.inside > DEEPEST {
            return Some(at);
        }
        if is_over {
            depth = Depth {
                around: depth.around,
                ..Depth::default()
            };
        }
        is_number = word.starts_with(|first: char| first.is_ascii_digit());
    }
    None
}

/// Where a text names constants for more than [`NUMBERS`].
fn too_many(text: &str) -> Option<usize> {
    let sizes = constants(text);
    let mut sum = 0_u32;
    let mut all = words(text).filter_map(|(at, word)| Some((at, sizes.get(word)?)));
    let last = all.find(|(_, size)| {
        sum = sum.saturating_add(**size);
        sum > NUMBERS
    });
    last.map(|(at, _)| at)
}

/// How many numbers each constant has, with those of the others that it names.
fn constants(text: &str) -> HashMap<&str, u32> {
    // What stands behind each name.
    let constants = declared(text).filter(|it| it.kind == "const").map(|it| {
        let start = it.at + it.name.len();
        let end = words(&text[start..]).find(|(_, word)| *word == ";");
        (it.name, start..end.map_or(text.len(), |(at, _)| start + at))
    });
    let constants: HashMap<&str, Range<usize>> = constants.collect();
    let mut sizes = HashMap::new();
    for (&name, range) in &constants {
        if sizes.contains_key(name) {
            continue;
        }
        // Each of these waits for the one behind it, and goes on where it
        // stopped. So a long chain takes nothing of the stack.
        let mut waiting = vec![(name, range.start, 1_u32)];
        while let Some((name, start, mut size)) = waiting.pop() {
            let mut needs = None;
            for (at, word) in words(&text[start..constants[name].end]) {
                let more = match (word, constants.get(word)) {
                    ("(" | ",", _) => 1,
                    (_, None) => 0,
                    (_, Some(range)) => match sizes.get(word) {
                        Some(&size) => size,
                        None => {
                            needs = Some((start + at, word, range.start));
                            break;
                        }
                    },
                };
                size = size.saturating_add(more);
            }
            match needs {
                Some((at, word, begins)) => {
                    waiting.extend([(name, at, size), (word, begins, 1)]);
                    // One that needs itself is a mistake, and others tell it.
                    sizes.insert(word, 0);
                }
                None => {
                    sizes.insert(name, size);
                }
            }
        }
    }
    sizes
}

/// Which function is too large with everything that it calls.
pub(super) fn in_calls(
    module: &Module,
    info: &ModuleInfo,
    ours: &Found,
) -> Result<(), (Handle<Function>, String)> {
    let sizes = module.functions.iter().zip(sizes(module, info, ours));
    let mut large = sizes.filter(|(_, size)| *size > LARGEST);
    large.next().map_or(Ok(()), |((handle, function), _)| {
        let name = function.name.as_deref().unwrap_or_default();
        let words = format!("`{name}` is too long. Each call adds all that it calls");
        Err((handle, words))
    })
}

/// How large each function is with everything that it calls.
pub(super) fn sizes(module: &Module, info: &ModuleInfo, ours: &Found) -> Vec<u32> {
    let numbers = Numbers::new(&module.types);
    with_calls(module, |handle, function| {
        if let Some(ours) = ours.which(handle) {
            return ours.about().size;
        }
        let mut size = function.expressions.len() as u32;
        statements(&function.body, &mut |statement, _| {
            size += match statement {
                Statement::Call { .. } => 0,
                Statement::Store { pointer, .. } => {
                    let known = (&function.expressions, &info[handle]);
                    1 + AROUND * numbers.around(*pointer, known, &module.types) as u32
                }
                _ => 1,
            };
        });
        size
    })
}

/// What each function takes, with that of all that it calls, each time that it
/// does. One can only call those before it.
fn with_calls(module: &Module, takes: impl Fn(Handle<Function>, &Function) -> u32) -> Vec<u32> {
    let mut all = Vec::with_capacity(module.functions.len());
    for (handle, function) in module.functions.iter() {
        let mut sum = takes(handle, function);
        statements(&function.body, &mut |statement, _| {
            if let Statement::Call { function, .. } = statement {
                sum = sum.saturating_add(all[function.index()]);
            }
        });
        all.push(sum);
    }
    all
}

/// Which function holds too much in its lists. Those that never change don't
/// count, see [`super::tables`].
pub(super) fn in_lists(
    module: &Module,
    info: &ModuleInfo,
) -> Result<(), (Handle<Function>, String)> {
    let Some(bytes) = bytes(module) else {
        return Ok(());
    };
    let size = |ty: Handle<Type>| match module.types[ty].inner {
        TypeInner::Array { .. } | TypeInner::Struct { .. } => bytes(ty),
        _ => 0,
    };
    let holds = with_calls(module, |handle, function| {
        let value = |value: Handle<Expression>| {
            let ty = info[handle][value].ty.handle();
            ty.filter(|_| is_held(function, value)).map_or(0, size)
        };
        let inputs = function.arguments.iter().map(|input| input.ty);
        let variables = function.local_variables.iter();
        let variables = variables.map(|(_, variable)| variable.ty);
        let expressions = function.expressions.iter();
        let written = expressions.filter(|(_, it)| is_written_out(&module.constants, it));
        let written = written.map(|(at, _)| {
            let info = &info[handle][at];
            info.ty
                .handle()
                .map_or(0, size)
                .saturating_mul(info.ref_count as u32)
        });
        let mut sum = total(inputs.chain(variables).map(size).chain(written));
        statements(&function.body, &mut |statement, _| {
            let values = match statement {
                Statement::Emit(values) => total(values.clone().map(value)),
                Statement::Call { result, .. } => result.map_or(0, value),
                _ => 0,
            };
            sum = sum.saturating_add(values);
        });
        sum
    });
    let mut functions = module.functions.iter().zip(holds);
    let large = functions.find(|(_, holds)| *holds > LISTS);
    large.map_or(Ok(()), |((handle, function), _)| {
        let name = function.name.as_deref().unwrap_or_default();
        let words = format!(
            "the lists of `{name}` take more than {LISTS} bytes. Each call adds those of the \
             function that it calls"
        );
        Err((handle, words))
    })
}

/// All of them, or as much as can be counted.
fn total(sizes: impl Iterator<Item = u32>) -> u32 {
    sizes.fold(0, u32::saturating_add)
}

/// Which constant or variable takes too much room, together with those before
/// it.
pub(super) fn in_room(module: &Module) -> Result<(), (Span, String)> {
    let Some(bytes) = bytes(module) else {
        return Ok(());
    };
    let fit = |all: &mut dyn Iterator<Item = (Span, Handle<Type>)>, most: u32, what: &str| {
        let mut taken = 0_u32;
        for (span, ty) in all {
            taken = taken.saturating_add(bytes(ty));
            if taken > most {
                return Err((span, format!("{what} take {most} bytes at most")));
            }
        }
        Ok(())
    };
    let all = &module.constants;
    let mut constants = all.iter().map(|(at, it)| (all.get_span(at), it.ty));
    fit(&mut constants, CONSTANTS, "the constants of a shader")?;
    let all = &module.global_variables;
    let mut variables = all.iter().map(|(at, it)| (all.get_span(at), it.ty));
    fit(&mut variables, ROOM, "the variables outside of functions")?;
    for (_, function) in module.functions.iter() {
        let all = &function.local_variables;
        let mut variables = all.iter().map(|(at, it)| (all.get_span(at), it.ty));
        fit(&mut variables, ROOM, "the variables of a function")?;
    }
    Ok(())
}

/// How many bytes each type takes. WGSL counts four for a `bool`. Only for types
/// that it doesn't have nobody can say that, and those are refused.
fn bytes(module: &Module) -> Option<impl Fn(Handle<Type>) -> u32> {
    let mut layouts = Layouter::default();
    layouts.update(module.to_ctx()).ok()?;
    let numbers = Numbers::new(&module.types);
    Some(move |ty: Handle<Type>| {
        let numbers = u32::try_from(4 * numbers[ty]).unwrap_or(u32::MAX);
        numbers.max(layouts[ty].size)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        bindings::Bindings, look::Program, shader::Mistake, testing::device, works::Workshop,
    };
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
            // WGSL has no such rows, but the library reads them.
            "comparisons" => format!(
                "{HEAD}{{ let a = true{}; return color; }}",
                " == true".repeat(many)
            ),
            "shifts" => format!(
                "{HEAD}{{ let a = 1u{}; return color; }}",
                " << 0u".repeat(many)
            ),
            "choices" => around("select(1.0, 2.0, 0.0 < ", ")"),
            "types" => format!(
                "{HEAD}{{ var a: {}f32{}; return color; }}",
                "array<".repeat(many),
                ", 1>".repeat(many)
            ),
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

    /// Whatever these limits let through can be read and made, also by a thread
    /// that has no more stack than the first one on Windows. Others have twice
    /// that.
    #[test]
    fn nothing_deep_takes_the_stack() {
        let (device, _) = device();
        let looks = Workshop::new(device, &Bindings::new(device)).looks;
        let on_a_small_stack = |text: String| {
            let file = "looks/nested.wgsl".into();
            let shader = Shared::new(Shader { file, text });
            let small = thread::Builder::new().name("small".into());
            let make = || looks.make(&shader).map(|_| ());
            thread::scope(|scope| {
                let made = small.stack_size(1 << 20).spawn_scoped(scope, make);
                made.unwrap().join().unwrap()
            })
        };
        // Few people have each kind of card, so this tells all that one refuses.
        let mut refused = Vec::new();
        for kind in [
            "sum",
            "signs",
            "brackets",
            "calls",
            "arguments",
            "choices",
            "both",
            "comparisons",
            "shifts",
            "types",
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
            if let Err(error) = on_a_small_stack(nested(kind, most)) {
                refused.push(format!("{most} {kind}: {error}"));
            }
            for many in [most + 1, 100_000] {
                let error = on_a_small_stack(nested(kind, many)).unwrap_err();
                let error = error.to_string();
                let is_ours = error.contains(TOO_DEEP) || error.ends_with(" at most");
                assert!(is_ours, "{many} {kind}: {error}");
            }
        }
        assert!(refused.is_empty(), "{}", refused.join("\n"));
    }

    fn read(text: String) -> Result<(), Mistake> {
        let file = "looks/mine.wgsl".into();
        Program::read(Shared::new(Shader { file, text })).map(|_| ())
    }

    /// Nothing here is compiled. That would take too long for a test.
    #[test]
    fn functions_that_call_each_other_twice_end_somewhere() {
        let twice = |levels: usize| {
            let calls = (1..=levels).map(|at| {
                let before = at - 1;
                format!(
                    "fn to_{at}(x: f32) -> f32 {{ return to_{before}(x) + to_{before}(-x); }}\n"
                )
            });
            let calls: String = calls.collect();
            format!(
                "fn to_0(x: f32) -> f32 {{ return source(vec2f(x)).a; }}\n{calls}\
                 {HEAD}{{ return color * to_{levels}(x); }}"
            )
        };
        read(twice(6)).unwrap();
        for levels in [8, 40, 900] {
            assert_eq!(
                read(twice(levels)).unwrap_err().to_string(),
                "looks/mine.wgsl:9:4: `to_8` is too long. Each call adds all that it calls",
            );
        }
        let reads = "sum += source(p);\n".repeat(120);
        read(format!("{HEAD}{{ var sum = color; {reads} return sum; }}")).unwrap();
    }

    /// The library writes every constant out wherever something names it.
    #[test]
    fn constants_that_double_end_somewhere() {
        let doubled = |levels: usize, back: bool| {
            let declared = (1..levels).map(|at| {
                let before = at - 1;
                format!("const C{at} = array(C{before}, C{before});\n")
            });
            let mut declared: Vec<_> = declared.collect();
            if back {
                declared.reverse();
            }
            let last = levels - 1;
            format!(
                "const C0 = array(1.0, 2.0);\n{}{HEAD}{{ let a = C{last}; return color; }}",
                declared.concat()
            )
        };
        let error = |text| read(text).unwrap_err().to_string();
        let words = "a shader takes 262144 numbers from its constants at most";
        for back in [false, true] {
            read(doubled(10, back)).unwrap();
            for levels in [20, 900] {
                let error = error(doubled(levels, back));
                assert!(error.ends_with(words), "{error}");
            }
        }
        // A list of colors can be used again and again.
        let list = "vec4f(0.1, 0.2, 0.3, 1.0), ".repeat(256);
        let uses = |many: usize| {
            let uses = "sum += INKS[i32(p.x) % 256] + INKS[3]; ".repeat(many);
            format!(
                "const INKS = array<vec4f, 256>({list});
                 {HEAD}{{ var sum = color; {uses} return sum; }}"
            )
        };
        read(uses(40)).unwrap();
        let error = error(uses(4000));
        assert!(
            error.starts_with("looks/mine.wgsl:2:") && error.ends_with(words),
            "{error}"
        );
        // Two that need each other are a mistake of another kind.
        let around = format!("const A = B; const B = A;{HEAD}{{ return color * A; }}");
        assert!(!read(around).unwrap_err().to_string().contains("at most"));
    }

    #[test]
    fn constants_have_an_end() {
        let one = |many: u32| {
            format!("{HEAD}{{\n let list = array<f32, {many}>(); return color * list[i32(x)]; }}")
        };
        read(one(1 << 16)).unwrap();
        let error = |text| read(text).unwrap_err().to_string();
        let words = "the constants of a shader take 262144 bytes at most";
        for many in [(1 << 16) + 1, 1 << 28] {
            assert_eq!(error(one(many)), format!("looks/mine.wgsl:2:13: {words}"));
        }
        let several = |many: u32| {
            let all = (0..many).map(|at| format!("const A{at} = array<f32, 4096>();\n"));
            format!("{}{HEAD}{{ return color; }}", all.collect::<String>())
        };
        read(several(16)).unwrap();
        assert_eq!(error(several(17)), format!("looks/mine.wgsl:17:1: {words}"));
    }

    #[test]
    fn a_pixel_holds_no_more_lists_than_a_card_takes() {
        // The longest list that WGSL lets a function build.
        let row = "color, ".repeat(2047);
        read(format!(
            "{HEAD}{{ let a = array({row}); return a[i32(x)]; }}"
        ))
        .unwrap();
        // Each of these holds 1000 numbers more for each time.
        let list = "var a: array<f32, 1000>; a[3] = x;";
        let half = "var a: array<f32, 500>; a[3] = x;";
        let one = format!("fn one(x: f32) -> f32 {{ {list} return a[i32(x)]; }}");
        let chain = |many: usize| {
            let next = |at: usize| {
                let before = at - 1;
                format!("fn to_{at}(x: f32) -> f32 {{ {list} return a[4] + to_{before}(x); }}")
            };
            let all: String = (1..=many).map(next).collect();
            format!(
                "fn to_0(x: f32) -> f32 {{ return x; }} {all} {HEAD}{{ return color * to_{many}(x); }}"
            )
        };
        let calls = |others: &str, before: &str, each: &str, many: usize| {
            let each = format!("y += {each};").repeat(many);
            format!("{others} {HEAD}{{ var y = x; {before} {each} return color * y; }}")
        };
        let parts = |many: usize| {
            let rows: Vec<_> = (0..many)
                .map(|at| format!("let row_{at} = ROWS[i32(x) + {at}];"))
                .collect();
            let rows = rows.concat();
            format!(
                "const ROWS: array<array<f32, 1000>, 2> = array<array<f32, 1000>, 2>();
                 {HEAD}{{ {rows} return color * row_0[i32(x)]; }}"
            )
        };
        let letters = {
            let row = format!("array({})", "true, false, ".repeat(50));
            let rows = format!("{row}, ").repeat(10);
            format!("const LETTERS = array({rows});")
        };
        let whole = |many: usize| {
            let copies = "a, ".repeat(many - 1);
            let row = "x, ".repeat(1000);
            format!("{HEAD}{{ let a = array({row}); return color * array({copies})[i32(x)][3]; }}")
        };
        let ways: [(&str, &dyn Fn(usize) -> String); 8] = [
            ("a function that is called", &|many| {
                calls(&one, "", "one(y)", many)
            }),
            ("one in one", &chain),
            ("given to one", &|many| {
                let take = "fn take(a: array<f32, 500>) -> f32 { return a[1]; }";
                calls(take, half, "take(a)", many - 1)
            }),
            ("given back", &|many| {
                let give = "fn give(x: f32) -> array<f32, 333> {
                    var a: array<f32, 333>; a[1] = x; return a; }";
                calls(give, "", "give(y)[2]", many)
            }),
            ("a part with a name", &parts),
            ("zeros that no constant can have", &|many| {
                let zeros = "y += array<mat4x4f, 62>()[i32(y)][1][2];";
                calls("", &zeros.repeat(many), "x", 1)
            }),
            ("a constant that not every card can have", &|many| {
                calls(
                    &letters,
                    "",
                    "select(0.0, 1.0, LETTERS[i32(y)][i32(x)])",
                    many,
                )
            }),
            ("a list of lists", &whole),
        ];
        for (name, text) in ways {
            read(text(8)).unwrap_or_else(|error| panic!("{name}: {error}"));
            let error = read(text(9)).expect_err(name).to_string();
            let words =
                "take more than 32768 bytes. Each call adds those of the function that it calls";
            assert!(
                error.contains("the lists of `") && error.ends_with(words),
                "{name}: {error}"
            );
        }
        // One that never changes is there for all pixels.
        let table = format!(
            "fn one(x: f32) -> f32 {{ return array({})[i32(x)]; }}",
            "0.5, ".repeat(1000)
        );
        read(calls(&table, "", "one(y)", 100)).unwrap();
    }

    #[test]
    fn variables_get_no_more_than_every_device_has() {
        let read = |text: &str| read(format!("{text}{HEAD}{{ return color; }}"));
        let error = |text| read(text).unwrap_err().to_string();
        let fits = "var<private> a: array<vec4f, 512>;
            fn one() { var a: array<vec4f, 511>; var b: vec4f; }
            fn two() { var a: array<vec4f, 512>; }
            fn three() { var a: array<bool, 2048>; }";
        read(fits).unwrap();
        assert_eq!(
            error("var<private> a: array<vec4f, 512>;\nvar<private> b: f32;\n"),
            "looks/mine.wgsl:2:1: the variables outside of functions take 8192 bytes at most"
        );
        assert_eq!(
            error("fn one() {\n var a: array<vec4f, 512>;\n var b: bool;\n}\n"),
            "looks/mine.wgsl:3:2: the variables of a function take 8192 bytes at most"
        );
        // One of these takes as much as a number.
        assert_eq!(
            error("fn one() { var a: array<bool, 2049>; }"),
            "looks/mine.wgsl:1:12: the variables of a function take 8192 bytes at most"
        );
    }
}
