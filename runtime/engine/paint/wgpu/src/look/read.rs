//! Reads an author's shader: what it declares, and what is wrong with it. That
//! needs no device, and nothing of the shader runs.
use super::{
    limits, statements, stop, tables, types,
    words::{Declared, declared, words},
};
use crate::shader::Mistake;
use nothing_picture::{Shader, Shared};
use std::{
    collections::HashSet,
    fmt::Display,
    hash::{Hash, Hasher},
    path::Path,
};
use wgpu::naga::{
    AddressSpace, Block, Expression, Function, FunctionArgument, GlobalVariable, Handle, Module,
    ScalarKind, Span, Statement, Type, TypeInner, VectorSize, WithSpan,
    common::wgsl::TypeContext,
    front::wgsl::{Frontend, Options, ParseError},
    valid::{
        Capabilities, ExpressionError, FunctionError, ModuleInfo, ValidationError, ValidationFlags,
        Validator,
    },
};

/// The function of ours that an author calls. Nothing asks this one for a color.
const SOURCE: &str = "fn source(q: vec2f) -> vec4f { return vec4f(q, q); }\n";

/// Names of WGSL that stand in our part. An author who gave them another
/// meaning would change it there as well.
const OURS: [&str; 2] = ["vec2f", "vec4f"];

/// An author's function doesn't get more than any device can do.
const CAPABILITIES: Capabilities = Capabilities::empty();

const NO_RESULT: &str = "it can end without a `return`";

/// What an author has to declare.
const EFFECT: &str = "fn effect(p: vec2f, color: vec4f, ..) -> vec4f";

/// A shader that somebody wrote, without a mistake in it.
#[derive(Debug)]
pub struct Program {
    shader: Shared<Shader>,
    pub(super) module: Module,
    pub(super) info: ModuleInfo,
    /// How many steps its functions have left, see [`stop`].
    pub(super) left: Handle<GlobalVariable>,
    controls: Vec<Control>,
    pub(super) effect: Handle<Function>,
    pub(super) reach: Option<Reach>,
}

/// The function that says how far a shader goes past its box.
#[derive(Debug)]
pub(super) struct Reach {
    pub(super) function: Handle<Function>,
    /// The place of each of its inputs among the controls.
    pub(super) takes: Vec<usize>,
}

/// Two of them are the same if the same text stands in the same file.
impl PartialEq for Program {
    fn eq(&self, other: &Self) -> bool {
        self.shader == other.shader
    }
}

impl Eq for Program {}

impl Hash for Program {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Shader::hash(&self.shader, state);
    }
}

/// An input of the function `effect` after the point and the color. The scene
/// says what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Control {
    pub name: String,
    pub kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Number,
    Color,
}

impl Program {
    /// If there is a mistake in the file, this fails with its name, the place
    /// and the reason.
    pub fn read(shader: Shared<Shader>) -> Result<Self, Mistake> {
        let (file, text) = (&*shader.file, text(&shader));
        let mistake = |at, words| Mistake::at(file, text, at, words);
        limits::in_text(text).map_err(|(at, words)| mistake(at, words))?;
        for Declared { at, name, .. } in declared(text) {
            if name == "source" || OURS.contains(&name) {
                let words = format!("`{name}` is already there. Yours needs another name");
                return Err(mistake(at, words));
            }
        }
        let (mut module, info) = checked(file, text)?;
        // Each of these leaves whatever was right as it is.
        let again = |module: &Module| {
            let wrong =
                |error: Box<WithSpan<_>>| Mistake::new(file, reason(error.as_inner(), module));
            validated(module).map_err(wrong)
        };
        tables::settle(&mut module, &info);
        let info = again(&module)?;
        tables::take_out(&mut module, &info);
        let info = again(&module)?;
        let reader = Reader { file, text, module };
        reader.refuse()?;
        limits::in_room(&reader.module).map_err(|(at, words)| reader.wrong(at, words))?;
        let is_large = limits::in_calls(&reader.module);
        let is_large = is_large.and_then(|()| limits::in_lists(&reader.module, &info));
        is_large.map_err(|(function, words)| {
            let name = reader.module.functions[function].name.as_deref();
            let at = reader.name(function, name.unwrap_or_default());
            mistake(at, words)
        })?;
        let effect = reader
            .function("effect")
            .ok_or_else(|| Mistake::new(file, format_args!("there is no `{EFFECT}` in it")))?;
        let controls = reader.controls(effect)?;
        let reach = reader.function("reach");
        let reach = reach.map(|function| reader.reach(function, &controls));
        let reach = reach.transpose()?;
        let mut module = reader.module;
        let left = stop::counting(&mut module, &info);
        let info = again(&module)?;
        Ok(Self {
            shader,
            module,
            info,
            left,
            controls,
            effect,
            reach,
        })
    }

    pub fn shader(&self) -> &Shared<Shader> {
        &self.shader
    }

    /// Say what is wrong with one of its functions.
    pub(super) fn wrong(&self, function: Handle<Function>, words: impl Display) -> Mistake {
        let name = &self.module.functions[function].name;
        let name = name.as_deref().unwrap_or_default();
        let text = text(&self.shader);
        let at = place_in(&self.module, function, name, text);
        Mistake::at(&self.shader.file, text, at, words)
    }

    /// What the scene has to say, in the order of the function's inputs.
    pub fn controls(&self) -> &[Control] {
        &self.controls
    }
}

/// The text without a mark that some editors put in front, where nobody sees it.
fn text(shader: &Shader) -> &str {
    let text = &*shader.text;
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

/// Everything that is wrong in WGSL itself.
fn checked(file: &Path, text: &str) -> Result<(Module, ModuleInfo), Mistake> {
    let parse = |text: &str| {
        let mut options = Options::new();
        options.capabilities = CAPABILITIES;
        Frontend::new_with_options(options).parse(text)
    };
    let mut module = parse(&format!("{text}\n{SOURCE}")).map_err(|error| {
        let is_theirs = place(&error).is_some_and(|at| at < text.len());
        // Otherwise something is still open where their text ends.
        let error = match parse(text) {
            Err(open) if !is_theirs => open,
            _ => error,
        };
        let at = place(&error).unwrap_or(text.len());
        Mistake::at(file, text, at, words_of(&error))
    })?;
    types::once(&mut module);
    let info = validated(&module).map_err(|error| {
        // The last one is the closest.
        let last = error.spans().last().map(|(span, _)| *span);
        let place = condition(error.as_inner(), &module).or(last);
        let place = place.and_then(Span::to_range);
        let at = place.map_or(0, |place| place.start);
        Mistake::at(file, text, at, reason(error.as_inner(), &module))
    })?;
    Ok((module, info))
}

fn validated(module: &Module) -> Result<ModuleInfo, Box<WithSpan<ValidationError>>> {
    Validator::new(ValidationFlags::all(), CAPABILITIES).validate(module)
}

/// Where a mistake shows first. The library has no place for some things, such
/// as a pointer to a variable.
fn place(error: &ParseError) -> Option<usize> {
    let mut places = error.labels().filter_map(|(span, _)| span.to_range());
    Some(places.next()?.start)
}

fn words_of(error: &ParseError) -> String {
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
    if notes.is_empty() {
        words
    } else {
        format!("{words} ({})", notes.join(", "))
    }
}

/// Say what is wrong. The library's own words count its expressions and types,
/// which means nothing to an author.
fn reason(error: &ValidationError, module: &Module) -> String {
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
fn named(inner: &TypeInner, module: &Module) -> String {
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

/// What is left to look at once the text is right as WGSL.
struct Reader<'a> {
    file: &'a Path,
    text: &'a str,
    module: Module,
}

impl Reader<'_> {
    /// A shader is a plain function. Nothing in it can belong to a whole pass.
    fn refuse(&self) -> Result<(), Mistake> {
        let module = &self.module;
        if let Some(entry) = module.entry_points.first() {
            let at = words(self.text).find(|(_, word)| *word == entry.name);
            let words = format!(
                "`{}` is an entry point. The engine only calls `effect`",
                entry.name
            );
            return Err(Mistake::at(
                self.file,
                self.text,
                at.map_or(0, |at| at.0),
                words,
            ));
        }
        if let Some((handle, value)) = module.overrides.iter().next() {
            let name = value.name.as_deref().unwrap_or_default();
            let words = format!(
                "`{name}` is an `override`. Only an input of `effect` gets its value from the scene"
            );
            return Err(self.wrong(module.overrides.get_span(handle), words));
        }
        for (handle, variable) in module.global_variables.iter() {
            if variable.space != AddressSpace::Private {
                let name = variable.name.as_deref().unwrap_or_default();
                let words = format!(
                    "`{name}` can't be here. A variable outside of a function is a \
                     `var<private>`, and the picture comes from `source`"
                );
                return Err(self.wrong(module.global_variables.get_span(handle), words));
            }
        }
        for (_, function) in module.functions.iter() {
            if function.result.is_some()
                && let Some(span) = falls_out(&function.body)
            {
                return Err(self.wrong(span, NO_RESULT));
            }
            for (handle, expression) in function.expressions.iter() {
                if matches!(expression, Expression::Derivative { .. }) {
                    let words = "a derivative can't be here. `source` reads any other point";
                    return Err(self.wrong(function.expressions.get_span(handle), words));
                }
            }
            let mut wrong = Ok(());
            statements(&function.body, &mut |statement, span| {
                let (span, words) = match statement {
                    Statement::Kill => (span, "`discard` can't be here. `vec4f()` paints nothing"),
                    Statement::ControlBarrier(_) | Statement::MemoryBarrier(_) => {
                        (span, "a barrier can't be here")
                    }
                    Statement::Call {
                        function: called,
                        arguments,
                        ..
                    } => match self.part(function, *called, arguments) {
                        Some(span) => (
                            span,
                            "a function gets a pointer to a whole variable, and this is a part of one",
                        ),
                        None => return,
                    },
                    _ => return,
                };
                if wrong.is_ok() {
                    wrong = Err(self.wrong(span, words));
                }
            });
            wrong?;
        }
        Ok(())
    }

    /// Where a call hands on a pointer to a part of a variable. WGSL has no such
    /// thing. The library lets it through, and then can't write it for Vulkan.
    fn part(
        &self,
        caller: &Function,
        called: Handle<Function>,
        given: &[Handle<Expression>],
    ) -> Option<Span> {
        let inputs = &self.module.functions[called].arguments;
        let mut given = given.iter().zip(inputs);
        let (part, _) = given.find(|(given, input)| {
            let is_part = matches!(
                caller.expressions[**given],
                Expression::Access { .. } | Expression::AccessIndex { .. }
            );
            is_part && matches!(self.module.types[input.ty].inner, TypeInner::Pointer { .. })
        })?;
        Some(caller.expressions.get_span(*part))
    }

    fn function(&self, name: &str) -> Option<Handle<Function>> {
        let mut functions = self.module.functions.iter();
        let named = |function: &Function| function.name.as_deref() == Some(name);
        Some(functions.find(|(_, function)| named(function))?.0)
    }

    /// The inputs of `effect` that the scene sets.
    fn controls(&self, effect: Handle<Function>) -> Result<Vec<Control>, Mistake> {
        let function = &self.module.functions[effect];
        let result = function.result.as_ref().map(|result| result.ty);
        let inputs = |count: usize| function.arguments.get(count).map(|input| input.ty);
        let fits = inputs(0).is_some_and(|ty| self.is_point(ty))
            && inputs(1).is_some_and(|ty| self.kind(ty) == Some(Kind::Color))
            && result.is_some_and(|ty| self.kind(ty) == Some(Kind::Color));
        if !fits {
            let at = self.name(effect, "effect");
            let words = format!("`effect` has another form. The engine calls `{EFFECT}`");
            return Err(Mistake::at(self.file, self.text, at, words));
        }
        let controls = function.arguments[2..].iter().map(|input| {
            let name = input.name.clone().unwrap_or_default();
            let kind = self.kind(input.ty).ok_or_else(|| {
                let words = format!(
                    "`{name}` is `{}`, but a control is `f32` or `vec4f`",
                    named(&self.module.types[input.ty].inner, &self.module),
                );
                Mistake::at(self.file, self.text, self.name(effect, &name), words)
            })?;
            Ok(Control { name, kind })
        });
        controls.collect()
    }

    /// It takes the same controls as `effect`. Their names say which is which, as
    /// they do in the scene, so it can have them in another order.
    fn reach(&self, reach: Handle<Function>, controls: &[Control]) -> Result<Reach, Mistake> {
        let function = &self.module.functions[reach];
        let place = |input: &FunctionArgument| {
            controls.iter().position(|control| {
                input.name.as_ref() == Some(&control.name)
                    && self.kind(input.ty) == Some(control.kind)
            })
        };
        let result = function.result.as_ref().map(|result| result.ty);
        let gives_a_number = result.and_then(|ty| self.kind(ty)) == Some(Kind::Number);
        let inputs = &function.arguments;
        let takes: Vec<_> = inputs.iter().map_while(place).collect();
        if takes.len() < controls.len() || takes.len() < inputs.len() || !gives_a_number {
            let wanted = controls.iter().map(|control| {
                let kind = match control.kind {
                    Kind::Number => "f32",
                    Kind::Color => "vec4f",
                };
                format!("{}: {kind}", control.name)
            });
            let wanted: Vec<_> = wanted.collect();
            let form = format!("fn reach({}) -> f32", wanted.join(", "));
            // The first one that isn't a control, if there is one.
            let differs = inputs.get(takes.len());
            let differs = differs.and_then(|input| input.name.as_deref());
            let (at, words) = match differs {
                Some(name) => (
                    name,
                    format!("`{name}` can't be here. The engine calls `{form}`"),
                ),
                None => (
                    "reach",
                    format!("`reach` has another form. The engine calls `{form}`"),
                ),
            };
            return Err(Mistake::at(
                self.file,
                self.text,
                self.name(reach, at),
                words,
            ));
        }
        let source = self.function("source").expect("it stands behind the text");
        if let Some(at) = self.call(reach, source) {
            let words = "`reach` can't call `source`. It is asked before there is a picture";
            return Err(self.wrong(at, words));
        }
        let function = reach;
        Ok(Reach { function, takes })
    }

    fn is_point(&self, ty: Handle<Type>) -> bool {
        matches!(self.module.types[ty].inner, TypeInner::Vector {
            size: VectorSize::Bi,
            scalar,
        } if scalar.kind == ScalarKind::Float)
    }

    fn kind(&self, ty: Handle<Type>) -> Option<Kind> {
        match self.module.types[ty].inner {
            TypeInner::Scalar(scalar) if scalar.kind == ScalarKind::Float => Some(Kind::Number),
            TypeInner::Vector {
                size: VectorSize::Quad,
                scalar,
            } if scalar.kind == ScalarKind::Float => Some(Kind::Color),
            _ => None,
        }
    }

    fn name(&self, function: Handle<Function>, name: &str) -> usize {
        place_in(&self.module, function, name, self.text)
    }

    /// Where a function calls another one, also through others.
    fn call(&self, from: Handle<Function>, to: Handle<Function>) -> Option<Span> {
        let mut found = None;
        let mut waiting = vec![from];
        let mut seen = vec![from];
        while let Some(function) = waiting.pop() {
            statements(
                &self.module.functions[function].body,
                &mut |statement, span| {
                    if let Statement::Call { function, .. } = statement {
                        if *function == to {
                            found = found.or(Some(span));
                        } else if !seen.contains(function) {
                            seen.push(*function);
                            waiting.push(*function);
                        }
                    }
                },
            );
        }
        found
    }

    fn wrong(&self, span: Span, words: impl Display) -> Mistake {
        let at = span.to_range().map_or(0, |place| place.start);
        Mistake::at(self.file, self.text, at, words)
    }
}

/// Where a function names something first, which can be itself.
fn place_in(module: &Module, function: Handle<Function>, name: &str, text: &str) -> usize {
    let span = module.functions.get_span(function).to_range();
    let start = span.map_or(0, |span| span.start);
    let at = words(&text[start..]).find(|(_, word)| *word == name);
    start + at.map_or(0, |at| at.0)
}

/// The `switch` at the end of a function that a `break` can leave. The library
/// takes it for granted that all of its cases return.
fn falls_out(body: &Block) -> Option<Span> {
    let (last, span) = body.span_iter().last()?;
    match last {
        Statement::Block(block) => falls_out(block),
        Statement::If { accept, reject, .. } => falls_out(accept).or_else(|| falls_out(reject)),
        Statement::Switch { cases, .. } => {
            if cases.iter().any(|case| leaves(&case.body)) {
                return Some(*span);
            }
            cases.iter().find_map(|case| falls_out(&case.body))
        }
        _ => None,
    }
}

/// Whether a `break` in a block belongs to what is around it.
fn leaves(block: &Block) -> bool {
    block.iter().any(|statement| match statement {
        Statement::Break => true,
        Statement::Block(block) => leaves(block),
        Statement::If { accept, reject, .. } => leaves(accept) || leaves(reject),
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<Program, Mistake> {
        Program::read(Shared::new(Shader {
            file: "looks/mine.wgsl".into(),
            text: text.to_owned(),
        }))
    }

    fn wrong(text: &str) -> String {
        read(text).expect_err("there is a mistake").to_string()
    }

    /// The text of a file whose third line is this one.
    fn with(line: &str) -> String {
        format!(
            "// A test\nfn effect(p: vec2f, color: vec4f, amount: f32) -> vec4f {{\n  {line}\n}}\n"
        )
    }

    #[test]
    fn the_inputs_after_the_first_two_are_the_controls() {
        let program = read(
            "fn half(x: f32) -> f32 { return x / 2.0; }\n\
             fn reach(높이: f32, ink: vec4<f32>) -> f32 { return half(높이); }\n\
             fn effect(at: vec2f, here: vec4f, 높이: f32, ink: vec4<f32>) -> vec4f {\n\
             return source(at) * half(높이) * ink; }",
        );
        let program = program.unwrap();
        let control = |name: &str, kind| Control {
            name: name.to_owned(),
            kind,
        };
        let expected = [control("높이", Kind::Number), control("ink", Kind::Color)];
        assert_eq!(program.controls(), expected);
    }

    #[test]
    fn a_shader_can_have_anything_that_a_plain_function_can() {
        for fine in [
            // Nobody sees a byte order mark or how lines end.
            "\u{feff}fn effect(p: vec2f, color: vec4f) -> vec4f {\r\n  return color;\r\n}\r\n",
            // No line break at the end, and a comment that ours can't fall into.
            "fn effect(p: vec2f, color: vec4f) -> vec4f { return color; } // source",
            "alias Ink = vec4f;\nstruct Tone { ink: Ink, much: f32 }\nconst SIZE = 4.0;\n\
             var<private> tone: Tone;\nfn add(x: ptr<function, f32>) { *x += SIZE; }\n\
             fn twice(x: ptr<function, f32>) { add(x); let same = x; add(same); }\n\
             fn effect(p: vec2f, color: Ink) -> Ink { var y = p.x; twice(&y); tone.much = y;\n\
             return color * tone.much; }",
            // The scene has a control of this name that nobody can set, so its
            // reader refuses it. In here it is a name like any other.
            "fn effect(p: vec2f, color: vec4f) -> vec4f { let reach = 1.0; return color * reach; }",
            "diagnostic(off, derivative_uniformity);\n\
             fn effect(p: vec2f, color: vec4f) -> vec4f { return color; }",
            // This ends a loop, and not the function.
            "fn effect(p: vec2f, color: vec4f) -> vec4f {\n\
             switch i32(p.x) { default: { loop { break; } return color; } } }",
        ] {
            assert!(read(fine).is_ok(), "{fine}: {:?}", read(fine).err());
        }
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
                "vec4 effect(vec2 p, vec4 color) {}".to_owned(),
                "1:1: expected global item (`struct`, `const`, `var`, `alias`, `fn`, \
                 `diagnostic`, `enable`, `requires`, `;`) or the end of the file, found \"vec4\"",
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
    fn a_file_has_to_declare_the_function() {
        for text in [
            "",
            "// fn effect(p: vec2f, color: vec4f) -> vec4f { return color; }",
            "const effect = 1.0;",
        ] {
            let words = "there is no `fn effect(p: vec2f, color: vec4f, ..) -> vec4f` in it";
            assert_eq!(wrong(text), format!("looks/mine.wgsl: {words}"), "{text}");
        }
        for (form, at) in [
            ("fn effect() -> vec4f { return vec4f(); }", 4),
            ("fn effect(p: vec2f) -> vec4f { return vec4f(p, p); }", 4),
            (
                "fn effect(color: vec4f, p: vec2f) -> vec4f { return color; }",
                4,
            ),
            (
                "fn effect(p: vec2f, color: vec4f) -> vec3f { return color.rgb; }",
                4,
            ),
            ("fn effect(p: vec2f, color: vec4f) { }", 4),
            (
                "fn effect(p: vec2i, color: vec4f) -> vec4f { return color; }",
                4,
            ),
        ] {
            let words = "`effect` has another form. The engine calls \
                         `fn effect(p: vec2f, color: vec4f, ..) -> vec4f`";
            assert_eq!(
                wrong(form),
                format!("looks/mine.wgsl:1:{at}: {words}"),
                "{form}"
            );
        }
    }

    #[test]
    fn a_control_is_a_number_or_a_color() {
        for (ty, name) in [
            ("i32", "i32"),
            ("bool", "bool"),
            ("vec2f", "vec2<f32>"),
            ("vec3f", "vec3<f32>"),
            ("vec4<i32>", "vec4<i32>"),
            ("array<f32, 2>", "array<f32, 2>"),
            ("Tone", "Tone"),
            ("texture_2d<f32>", "texture_2d<f32>"),
        ] {
            let text = format!(
                "struct Tone {{ steps: f32 }}\nfn effect(p: vec2f, color: vec4f,\n  // steps\n  \
                 steps: {ty}) -> vec4f {{ return color; }}"
            );
            let words = format!("`steps` is `{name}`, but a control is `f32` or `vec4f`");
            assert_eq!(wrong(&text), format!("looks/mine.wgsl:4:3: {words}"));
        }
    }

    #[test]
    fn a_shader_is_a_plain_function() {
        let effect = "fn effect(p: vec2f, color: vec4f) -> vec4f { return color; }\n";
        for (rest, words) in [
            (
                "@fragment\nfn paint() -> @location(0) vec4f { return vec4f(); }",
                "3:4: `paint` is an entry point. The engine only calls `effect`",
            ),
            (
                "alias Row = array<f32, 2>; alias Line = array<f32, 2>;\n@compute \
                 @workgroup_size(1)\nfn sum(@builtin(local_invocation_id) id: vec3u) { }",
                "4:4: `sum` is an entry point. The engine only calls `effect`",
            ),
            (
                "@group(0) @binding(0) var other: texture_2d<f32>;",
                "2:23: `other` can't be here. A variable outside of a function is a \
                 `var<private>`, and the picture comes from `source`",
            ),
            (
                "var<workgroup> sum: f32;",
                "2:1: `sum` can't be here. A variable outside of a function is a \
                 `var<private>`, and the picture comes from `source`",
            ),
            (
                "alias Row = array<f32, 2>; alias Line = array<f32, 2>;\n\
                 @group(0) @binding(0) var film: texture_external;",
                "1:1: Capability Capabilities(TEXTURE_EXTERNAL) is required",
            ),
            (
                "alias Row = array<f32, 2>; alias Line = array<f32, 2>;\n\
                 override steps = vec3u(1, 2, 3).z;",
                "3:1: `steps` is an `override`. Only an input of `effect` gets its value from \
                 the scene",
            ),
            (
                "override much: f32 = 0.5;",
                "2:1: `much` is an `override`. Only an input of `effect` gets its value from \
                 the scene",
            ),
            (
                "fn edge(x: f32) -> f32 { return fwidth(x); }",
                "2:33: a derivative can't be here. `source` reads any other point",
            ),
            (
                "fn cut(x: f32) { if x > 1.0 { for (var i = 0; i < 2; i++) { discard; } } }",
                "2:61: `discard` can't be here. `vec4f()` paints nothing",
            ),
            (
                "fn wait() { switch 1 { default: { workgroupBarrier(); } } }",
                "2:35: a barrier can't be here",
            ),
            (
                "struct Row { size: f32 }\nfn more(x: ptr<function, f32>) { *x += 1.0; }\n\
                 fn grow(row: ptr<function, Row>) { if row.size < 1.0 { more(&row.size); } }",
                "4:62: a function gets a pointer to a whole variable, and this is a part of one",
            ),
            (
                "var<private> sizes: array<f32, 3>;\nfn more(x: ptr<private, f32>) { *x += 1.0; }\n\
                 fn grow(i: i32) { let one = &sizes[i]; more(one); }",
                "4:30: a function gets a pointer to a whole variable, and this is a part of one",
            ),
            (
                "fn source(q: vec2f) -> vec4f { return vec4f(q, q); }",
                "2:4: `source` is already there. Yours needs another name",
            ),
            (
                "const source = 1.0;",
                "2:7: `source` is already there. Yours needs another name",
            ),
        ] {
            let text = format!("{effect}{rest}");
            assert_eq!(wrong(&text), format!("looks/mine.wgsl:{words}"), "{rest}");
        }
    }

    #[test]
    fn reach_takes_the_same_controls_and_no_picture() {
        let effect = "fn effect(p: vec2f, color: vec4f, wide: f32, ink: vec4f) -> vec4f {\n\
                      return color; }\n";
        let form = "The engine calls `fn reach(wide: f32, ink: vec4f) -> f32`";
        for (reach, at, differs) in [
            ("() -> f32 { return 1.0; }", 4, None),
            ("(wide: f32) -> f32 { return 1.0; }", 4, None),
            ("(wide: f32, ink: vec4f) -> vec4f { return ink; }", 4, None),
            ("(wide: f32, ink: vec4f) { }", 4, None),
            (
                "(wide: f32, tint: vec4f) -> f32 { return 1.0; }",
                21,
                Some("tint"),
            ),
            (
                "(wide: f32, ink: f32) -> f32 { return 1.0; }",
                21,
                Some("ink"),
            ),
            (
                "(wide: f32, ink: vec4f, more: f32) -> f32 { return 1.0; }",
                33,
                Some("more"),
            ),
            (
                "(ink: vec4f, more: f32, wide: f32) -> f32 { return 1.0; }",
                22,
                Some("more"),
            ),
        ] {
            let what = match differs {
                Some(name) => format!("`{name}` can't be here"),
                None => "`reach` has another form".to_owned(),
            };
            assert_eq!(
                wrong(&format!("{effect}fn reach{reach}")),
                format!("looks/mine.wgsl:3:{at}: {what}. {form}"),
                "{reach}"
            );
        }
        let words = "`reach` can't call `source`. It is asked before there is a picture";
        let straight = "fn reach(wide: f32, ink: vec4f) -> f32 { return source(vec2f()).a; }";
        let through = "fn reach(wide: f32, ink: vec4f) -> f32 { return one(); }\n\
                       fn one() -> f32 { return two(); }\n\
                       fn two() -> f32 { return source(vec2f()).a; }";
        for (reach, at) in [(straight, "3:49"), (through, "5:26")] {
            let text = format!("{effect}{reach}");
            assert_eq!(wrong(&text), format!("looks/mine.wgsl:{at}: {words}"));
        }
        assert!(
            read(
                "const reach = 1.0;\nfn effect(p: vec2f, color: vec4f) -> vec4f { return color; }"
            )
            .is_ok()
        );
    }
}
