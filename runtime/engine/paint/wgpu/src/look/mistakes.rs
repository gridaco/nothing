//! Says what the library finds wrong in words that help an author.
//!
//! Most of its own words do. Others count its expressions and types, or don't
//! say what to write in place of something.
use super::{statements, words::words};
use std::collections::HashSet;
use wgpu::naga::{
    Module, Span, Statement, TypeInner, WithSpan,
    common::wgsl::TypeContext,
    front::wgsl::ParseError,
    valid::{ExpressionError, FunctionError, ValidationError},
};

pub(super) const NO_RESULT: &str = "it can end without a `return`";

/// Where the library stopped to understand a text, and why.
pub(super) fn in_text(error: &ParseError, text: &str) -> (usize, String) {
    let at = place(error).unwrap_or(text.len());
    // A number that is written without a type gets one of these in the end.
    let plain = |words: &str| {
        let words = words.replace("{AbstractInt}", "i32");
        words.replace("{AbstractFloat}", "f32")
    };
    let words = plain(error.message()).replace("found \"\"", "found the end of the file");
    let mut notes: Vec<_> = error.notes().map(str::to_owned).collect();
    // The library has a note for each type that a function takes. No device has
    // to know numbers of other sizes.
    let mut types = Vec::new();
    for note in &notes {
        let ty = note.strip_prefix("allowed type: ").map(plain);
        types.extend(ty.filter(|ty| !ty.contains("16") && !ty.contains("64")));
    }
    let mut seen = HashSet::new();
    types.retain(|ty| seen.insert(ty.clone()));
    if let (Some((_, is)), false) = (error.labels().nth(1), types.is_empty()) {
        notes = vec![plain(is), format!("allowed: {}", types.join(", "))];
    }
    // The library shows what an `alias` stands for, and still takes a list with
    // one for another type.
    let mut names = HashSet::new();
    let mut names_in = words.split('`').skip(1).step_by(2);
    if names_in.any(|name| !names.insert(name)) {
        let words = "they only differ by an `alias`. Write the type itself in its place";
        notes.push(words.to_owned());
    }
    notes.extend(from_glsl(&words, text, at));
    if notes.is_empty() {
        (at, words)
    } else {
        (at, format!("{words} ({})", notes.join(", ")))
    }
}

/// Where a mistake in a text shows first. The library has no place for some
/// things, such as a pointer to a variable.
pub(super) fn place(error: &ParseError) -> Option<usize> {
    let mut places = error.labels().filter_map(|(span, _)| span.to_range());
    Some(places.next()?.start)
}

/// Many know GLSL. It writes a type in front of a name, and most of its types
/// have other names. If the library stopped because of that, say what WGSL has.
fn from_glsl(error: &str, text: &str, at: usize) -> Option<String> {
    let mut words = words(text);
    let mut before = "";
    let here = loop {
        match words.next()? {
            (start, word) if start < at => before = word,
            (start, word) => break (start == at).then_some(word)?,
        }
    };
    let says = |begin: &str| error.starts_with(begin);
    let (theirs, ours) = if says("no definition in scope") || error.contains("template argument") {
        (here.to_owned(), format!("`{}`", in_wgsl(here)?))
    } else if says("expected global item") {
        let (_, name) = words.next()?;
        let is_function = words.next().is_some_and(|(_, next)| next == "(");
        let ours = match (here, in_wgsl(here)) {
            ("void", _) => format!("`fn {name}(..)`"),
            (_, Some(ty)) if is_function => format!("`fn {name}(..) -> {ty}`"),
            (_, ty) => format!("`var<private> {name}: {}`", ty?),
        };
        (format!("{here} {name}"), ours)
    } else if says("expected assignment") {
        let ty = in_wgsl(before)?;
        let ours = format!("`let {here}: {ty}` or `var {here}: {ty}`");
        (format!("{before} {here}"), ours)
    } else if says("expected `:`") || says("expected operation") {
        let ours = format!("`{here}: {}`", in_wgsl(before)?);
        (format!("{before} {here}"), ours)
    } else {
        return None;
    };
    Some(format!("`{theirs}` is GLSL. WGSL has {ours}"))
}

/// What WGSL calls a type of GLSL.
fn in_wgsl(ty: &str) -> Option<String> {
    let ty = match ty {
        "float" => "f32",
        "int" => "i32",
        "uint" => "u32",
        "bool" => "bool",
        _ => {
            let kind = ty.strip_suffix(['2', '3', '4'])?;
            let size = &ty[kind.len()..];
            return Some(match kind {
                "vec" | "mat2x" | "mat3x" | "mat4x" => format!("{ty}f"),
                "ivec" => format!("vec{size}i"),
                "uvec" => format!("vec{size}u"),
                "bvec" => format!("vec{size}<bool>"),
                "mat" => format!("mat{size}x{size}f"),
                _ => return None,
            });
        }
    };
    Some(ty.to_owned())
}

/// What is wrong with a module that the library understands, and where.
pub(super) fn in_module(error: &WithSpan<ValidationError>, module: &Module) -> (usize, String) {
    // The last one is the closest.
    let last = error.spans().last().map(|(span, _)| *span);
    let error = error.as_inner();
    let place = condition(error, module).or(last);
    let place = place.and_then(Span::to_range);
    (place.map_or(0, |place| place.start), reason(error, module))
}

/// The library's own words count its expressions and types, which means nothing
/// to an author.
pub(super) fn reason(error: &ValidationError, module: &Module) -> String {
    if let ValidationError::Function { source, .. } = error {
        match source {
            FunctionError::Expression {
                source:
                    ExpressionError::InvalidBinaryOperandTypes {
                        op,
                        lhs_type,
                        rhs_type,
                        ..
                    },
                ..
            } => {
                let types = [lhs_type, rhs_type].map(|inner| named(inner, module));
                let sign = wgpu::naga::back::binary_operation_str(*op);
                return format!("`{} {sign} {}` isn't possible", types[0], types[1]);
            }
            FunctionError::InvalidReturnType {
                expression: None, ..
            } => return NO_RESULT.to_owned(),
            FunctionError::InvalidIfType(_) => return "`if` needs a `bool`".to_owned(),
            _ => {}
        }
    }
    let mut last: &dyn std::error::Error = error;
    while let Some(cause) = last.source() {
        last = cause;
    }
    last.to_string()
}

/// Where a condition of the wrong type is asked for. The library shows where
/// its value comes from, which can be somewhere else.
fn condition(error: &ValidationError, module: &Module) -> Option<Span> {
    let ValidationError::Function { handle, source, .. } = error else {
        return None;
    };
    let FunctionError::InvalidIfType(wrong) = source else {
        return None;
    };
    let mut found = None;
    let body = &module.functions[*handle].body;
    statements(body, &mut |statement, span| match statement {
        Statement::If { condition, .. } if condition == wrong => found = found.or(Some(span)),
        _ => {}
    });
    found
}

/// What an author calls a type.
pub(super) fn named(inner: &TypeInner, module: &Module) -> String {
    let context = module.to_ctx();
    let known = module.types.iter().find(|(_, ty)| ty.inner == *inner);
    if let Some((ty, _)) = known {
        return context.type_to_string(ty);
    }
    let mut name = String::new();
    // Writing into a string always works.
    let _ = context.write_type_inner(inner, &mut name);
    name
}

#[cfg(test)]
mod tests {
    use super::super::Program;
    use nothing_picture::{Shader, Shared};

    fn wrong(text: &str) -> String {
        let (file, text) = ("looks/mine.wgsl".into(), text.to_owned());
        let read = Program::read(Shared::new(Shader { file, text }));
        read.expect_err("there is a mistake").to_string()
    }

    /// The text of a file whose third line is this one.
    fn with(line: &str) -> String {
        format!(
            "// A test\nfn effect(p: vec2f, color: vec4f, amount: f32) -> vec4f {{\n  {line}\n}}\n"
        )
    }

    #[test]
    fn mistakes_in_the_language_name_the_line_and_the_reason() {
        for (text, words) in [
            (
                with("return colour;"),
                "3:10: no definition in scope for identifier: `colour`",
            ),
            (
                with("return color color;"),
                "3:16: expected `;`, found \"color\"",
            ),
            (
                with("return color;\r\n  }\r\n fn b() -> f32 { return colour;"),
                "5:25: no definition in scope for identifier: `colour`",
            ),
            (
                with("return /* 두께 */ colour;"),
                "3:19: no definition in scope for identifier: `colour`",
            ),
            (
                with("return vec3f(1.0);"),
                "3:10: expected `vec4<f32>`, found `vec3<f32>`",
            ),
            (
                with("return mix(color, color);"),
                "3:10: wrong number of arguments: expected 3, found 2",
            ),
            (
                with("let n = 1; return mix(color, color, n);"),
                "3:21: wrong type passed as argument #3 to `mix` (argument #3 has type `i32`, \
                 allowed: f32, vec2<f32>, vec3<f32>, vec4<f32>)",
            ),
            (
                with("return clamp(color, 0, 1);"),
                "3:10: inconsistent type passed as argument #2 to `clamp` (argument #2 has type \
                 i32, allowed: vec4<f32>)",
            ),
            (
                with("var c = color; c.rgb = c.rgb; return c;"),
                "3:18: invalid left-hand side of assignment (WGSL does not support assignments \
                 to swizzles, consider assigning each component individually)",
            ),
            // These come from the second look at the text, which counts types
            // and expressions in its own words.
            (
                with("return color + p;"),
                "3:10: `vec4<f32> + vec2<f32>` isn't possible",
            ),
            (
                with("let n = 3; return color * n;"),
                "3:21: `vec4<f32> * i32` isn't possible",
            ),
            (
                with("if amount { return color; } return color;"),
                "3:3: `if` needs a `bool`",
            ),
            (
                with("switch amount { default: { return color; } }"),
                "3:10: invalid `switch` selector",
            ),
            (with("let x = color;"), "2:1: it can end without a `return`"),
            // The library takes these two for right.
            (
                with("switch i32(amount) { case 1: { break; } default: { return color; } }"),
                "3:3: it can end without a `return`",
            ),
            (
                with("{ switch 1 { default: { if amount > 0.0 { break; } return color; } } }"),
                "3:5: it can end without a `return`",
            ),
            (
                with("return color * half(amount); } fn half(a: f32, b: f32) -> f32 { return a;"),
                "3:18: Requires 2 arguments, but 1 are provided",
            ),
            (
                with("return color * half(amount); } fn half(a: f32) -> f32 { return half(a);"),
                "3:37: declaration of `half` is recursive",
            ),
            // An `alias` in a list is another type to the library.
            (
                format!(
                    "alias Ink = vec4f;\n{}",
                    with("let inks: array<Ink, 1> = array(color); return inks[0];")
                ),
                "4:7: the type of `inks` is expected to be `array<vec4<f32>, 1>`, but got \
                 `array<vec4<f32>, 1>` (they only differ by an `alias`. Write the type itself \
                 in its place)",
            ),
            (
                format!(
                    "alias Row = array<f32, 2>;\nfn put(row: ptr<function, Row>) {{ }}\n{}",
                    with("var row = array(1.0, 2.0); put(&row); return color;")
                ),
                "5:34: expected `ptr<function, array<f32, 2>>`, found \
                 `ptr<function, array<f32, 2>>` (they only differ by an `alias`. Write the \
                 type itself in its place)",
            ),
            (
                with("return subgroupAdd(color);"),
                "3:10: Shader requires capability Capabilities(SUBGROUP)",
            ),
            (
                "effect(p: vec2f, color: vec4f) -> vec4f { return color; }".to_owned(),
                "1:1: expected global item (`struct`, `const`, `var`, `alias`, `fn`, \
                 `diagnostic`, `enable`, `requires`, `;`) or the end of the file, found \"effect\"",
            ),
        ] {
            assert_eq!(wrong(&text), format!("looks/mine.wgsl:{words}"), "{text}");
        }
    }

    #[test]
    fn what_is_still_open_at_the_end_is_told_there() {
        for (text, words) in [
            (
                "fn effect(p: vec2f, color: vec4f) -> vec4f {\n  return color;\n",
                "3:1: expected statement, found the end of the file",
            ),
            (
                "fn effect(p: vec2f, color: vec4f) -> vec4f {\n  return color;\n}\n/* and",
                "4:1: unterminated block comment",
            ),
            (
                "diagnostic(off, derivative_uniformity);\nfn half(x: f32) -> f32 {",
                "2:25: expected statement, found the end of the file",
            ),
            (
                "fn effect(p: vec2f, color: vec4f) -> vec4f { return color; }\nconst PI = 3.14",
                "2:16: expected `;`, found the end of the file",
            ),
        ] {
            assert_eq!(wrong(text), format!("looks/mine.wgsl:{words}"), "{text}");
        }
    }

    #[test]
    fn whoever_writes_glsl_learns_what_wgsl_has() {
        // The end of the message, in brackets.
        let hint = |text: &str| {
            let words = wrong(text);
            let (_, hint) = words.rsplit_once(" (`").expect(&words);
            format!("`{}", hint.trim_end_matches(')'))
        };
        for (line, words) in [
            (
                "vec2 ray = p;",
                "`vec2 ray` is GLSL. WGSL has `let ray: vec2f` or `var ray: vec2f`",
            ),
            (
                "bool on;",
                "`bool on` is GLSL. WGSL has `let on: bool` or `var on: bool`",
            ),
            (
                "for (int i = 0; i < 3; i++) { }",
                "`int i` is GLSL. WGSL has `let i: i32` or `var i: i32`",
            ),
            (
                "const float PI = 3.14;",
                "`float PI` is GLSL. WGSL has `PI: f32`",
            ),
            ("let a = float(3);", "`float` is GLSL. WGSL has `f32`"),
            (
                "let turn = mat2(1.0, 0.0, 0.0, 1.0);",
                "`mat2` is GLSL. WGSL has `mat2x2f`",
            ),
            ("var a: vec2 = p;", "`vec2` is GLSL. WGSL has `vec2f`"),
            ("var a: bvec3; ", "`bvec3` is GLSL. WGSL has `vec3<bool>`"),
        ] {
            assert_eq!(hint(&with(line)), words, "{line}");
        }
        for (rest, words) in [
            (
                "float noise(vec2 p) { return 0.0; }",
                "`float noise` is GLSL. WGSL has `fn noise(..) -> f32`",
            ),
            (
                "void main() { }",
                "`void main` is GLSL. WGSL has `fn main(..)`",
            ),
            (
                "ivec2 at = ivec2(1);",
                "`ivec2 at` is GLSL. WGSL has `var<private> at: vec2i`",
            ),
            (
                "fn turn(vec2 at) -> vec2f { return at; }",
                "`vec2 at` is GLSL. WGSL has `at: vec2f`",
            ),
            (
                "struct Dot { mat4x3 to; uint n; };",
                "`mat4x3 to` is GLSL. WGSL has `to: mat4x3f`",
            ),
        ] {
            assert_eq!(
                hint(&format!("{rest}\n{}", with("return color;"))),
                words,
                "{rest}"
            );
        }
        // The same words can stand in WGSL, or beside another mistake.
        for (line, words) in [
            (
                "var on: bool var x = 1.0; return color;",
                "3:16: expected `;`, found \"var\"",
            ),
            (
                "let a: f32 = vec2(1.0, 2.0); return color;",
                "3:7: the type of `a` is expected to be `f32`, but got `vec2<f32>`",
            ),
            (
                "return color * colour;",
                "3:18: no definition in scope for identifier: `colour`",
            ),
        ] {
            assert_eq!(
                wrong(&with(line)),
                format!("looks/mine.wgsl:{words}"),
                "{line}"
            );
        }
    }
}
