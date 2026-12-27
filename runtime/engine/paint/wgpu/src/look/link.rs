//! Puts an author's functions and our part of the shader together.
//!
//! Each of the two is read by itself, and they only meet as modules. So their
//! names never get in each other's way, whatever an author chooses. And a
//! mistake is always one in the author's own text, with its own lines.
mod by_index;
mod lists_of_one;
mod moves;
mod spare;
pub(super) mod two_rows;
mod unpacked;

use super::{
    Control, Program, blocks_mut,
    contract::{EFFECT, READ},
    types,
};
use std::fmt::Write;
use wgpu::Backend;
use wgpu::naga::{
    Arena, Block, Constant, EntryPoint, Expression, Function, GlobalVariable, Handle, Module, Span,
    Statement, Type, front::wgsl, valid::ModuleInfo,
};

const OURS: &str = concat!(
    include_str!("../shaders/works.wgsl"),
    include_str!("../shaders/light.wgsl"),
    include_str!("../shaders/look.wgsl"),
);

/// So many rows about the input come before the ones of the controls.
pub(super) const ROWS: usize = 4;

/// A module with the entry points of `look.wgsl` that calls the author's
/// functions, for a device that works like this.
pub(super) fn linked(program: &Program, backend: Backend) -> Module {
    let ours = ours(program.controls());
    let mut module = program.module.clone();
    fit(&mut module, &program.info, backend);
    let mut theirs = module.functions.take();
    let mut now = Now::default();
    now.move_things(&ours, program.left, &mut module);

    // A function can only call those before it. So the author's stand between the
    // one that they call and those that call them.
    for (_, function) in ours.functions.iter() {
        let handle = match function.name.as_deref() {
            Some(EFFECT) => {
                let stands = |function| {
                    let found = program.ours.which(function)?;
                    Some(now.function(&ours, found.about().stands))
                };
                let theirs = move_theirs(theirs.take(), stands, &mut module);
                theirs[program.effect.index()]
            }
            Some("begin") => {
                let begin = begin(program, &mut module);
                module.functions.append(begin, Span::UNDEFINED)
            }
            _ => {
                let function = now.moved(function.clone());
                module.functions.append(function, Span::UNDEFINED)
            }
        };
        now.functions.push(handle);
    }
    let entries = ours.entry_points.into_iter().map(|entry| EntryPoint {
        function: now.moved(entry.function),
        ..entry
    });
    module.entry_points = entries.collect();
    module
}

/// Work around what goes wrong with an author's functions on devices like this.
pub(super) fn fit(module: &mut Module, info: &ModuleInfo, backend: Backend) {
    match backend {
        Backend::Metal => spare::keep(module),
        Backend::Dx12 => {
            two_rows::load(module, info);
            unpacked::limit(module);
            lists_of_one::keep(module);
            by_index::write(module);
        }
        _ => {}
    }
}

/// Our part, with a function in the author's place that takes the same inputs.
fn ours(controls: &[Control]) -> Module {
    let (mut inputs, mut values) = (String::new(), String::new());
    for (row, control) in controls.iter().enumerate() {
        let (ty, part) = (control.kind.ty(), control.kind.part());
        let row = ROWS + row;
        // Writing into a string always works.
        let _ = write!(inputs, ", input_{row}: {ty}");
        let _ = write!(values, ", numbers[about.rows + {row}u]{part}");
    }
    let text = format!(
        "{OURS}
        const READ: u32 = {READ};
        fn {EFFECT}(p: vec2f, color: vec4f{inputs}) -> vec4f {{ return color; }}
        fn asked(p: vec2f, color: vec4f) -> vec4f {{ return {EFFECT}(p, color{values}); }}"
    );
    wgsl::parse_str(&text)
        .unwrap_or_else(|error| panic!("our part of a shader: {}", error.emit_to_string(&text)))
}

/// Gives each of the author's variables outside of functions its first value.
/// One point must not find what another one has left. Only what they can take is
/// for all of them together.
fn begin(program: &Program, module: &mut Module) -> Function {
    let mut function = Function::default();
    let variables = program.module.global_variables.iter();
    for (handle, _) in variables.filter(|(handle, _)| *handle != program.left) {
        let GlobalVariable { ty, init, .. } = module.global_variables[handle];
        let value = match init {
            Some(init) => {
                let constant = Constant {
                    name: None,
                    ty,
                    init,
                };
                Expression::Constant(module.constants.append(constant, Span::UNDEFINED))
            }
            None => Expression::ZeroValue(ty),
        };
        let mut add = |expression| function.expressions.append(expression, Span::UNDEFINED);
        let (pointer, value) = (add(Expression::GlobalVariable(handle)), add(value));
        let store = Statement::Store { pointer, value };
        function.body.push(store, Span::UNDEFINED);
    }
    function
}

/// Where the things of our part are now, by their old numbers.
#[derive(Default)]
struct Now {
    types: Vec<Handle<Type>>,
    expressions: Vec<Handle<Expression>>,
    constants: Vec<Handle<Constant>>,
    variables: Vec<Handle<GlobalVariable>>,
    functions: Vec<Handle<Function>>,
}

impl Now {
    /// Move everything of our part that isn't a function. `left` is there
    /// already.
    fn move_things(&mut self, ours: &Module, left: Handle<GlobalVariable>, to: &mut Module) {
        for (_, ty) in ours.types.iter() {
            let mut ty = ty.clone();
            for part in types::parts_mut(&mut ty) {
                *part = self.types[part.index()];
            }
            self.types.push(to.types.insert(ty, Span::UNDEFINED));
        }
        for (_, expression) in ours.global_expressions.iter() {
            let mut expression = expression.clone();
            if let Some(ty) = types::of_expression(&mut expression) {
                *ty = self.types[ty.index()];
            }
            self.move_names(&mut expression);
            match &mut expression {
                Expression::Compose { components, .. } => {
                    for part in components {
                        *part = self.expressions[part.index()];
                    }
                }
                Expression::Splat { value, .. } => *value = self.expressions[value.index()],
                _ => {}
            }
            let expressions = &mut to.global_expressions;
            (self.expressions).push(expressions.append(expression, Span::UNDEFINED));
        }
        for (_, constant) in ours.constants.iter() {
            let constant = Constant {
                name: constant.name.clone(),
                ty: self.types[constant.ty.index()],
                init: self.expressions[constant.init.index()],
            };
            (self.constants).push(to.constants.append(constant, Span::UNDEFINED));
        }
        for (_, variable) in ours.global_variables.iter() {
            if variable.name.as_deref() == Some("left") {
                self.variables.push(left);
                continue;
            }
            let variable = GlobalVariable {
                ty: self.types[variable.ty.index()],
                init: variable.init.map(|init| self.expressions[init.index()]),
                ..variable.clone()
            };
            let variables = &mut to.global_variables;
            (self.variables).push(variables.append(variable, Span::UNDEFINED));
        }
    }

    /// Whatever an expression names outside of its function, but for its type.
    fn move_names(&self, expression: &mut Expression) {
        match expression {
            Expression::Constant(constant) => *constant = self.constants[constant.index()],
            Expression::GlobalVariable(variable) => *variable = self.variables[variable.index()],
            Expression::CallResult(function) => *function = self.functions[function.index()],
            _ => {}
        }
    }

    /// A function of ours, with everything that it names.
    fn moved(&self, mut function: Function) -> Function {
        for ty in types::of_function(&mut function) {
            *ty = self.types[ty.index()];
        }
        for (_, expression) in function.expressions.iter_mut() {
            self.move_names(expression);
        }
        call(&mut function.body, &self.functions);
        function
    }

    fn function(&self, ours: &Module, name: &str) -> Handle<Function> {
        let mut all = ours.functions.iter().zip(&self.functions);
        let found = all.find(|((_, function), _)| function.name.as_deref() == Some(name));
        *found.expect("it comes before the author's functions").1
    }
}

/// Add the author's functions. What `stands` for one of ours takes its place.
/// The answer is where they are now, by their old numbers.
fn move_theirs(
    mut theirs: Arena<Function>,
    stands: impl Fn(Handle<Function>) -> Option<Handle<Function>>,
    to: &mut Module,
) -> Vec<Handle<Function>> {
    let mut now = Vec::new();
    for (handle, mut function, span) in theirs.drain() {
        if let Some(ours) = stands(handle) {
            now.push(ours);
            continue;
        }
        for (_, expression) in function.expressions.iter_mut() {
            if let Expression::CallResult(function) = expression {
                *function = now[function.index()];
            }
        }
        call(&mut function.body, &now);
        now.push(to.functions.append(function, span));
    }
    now
}

/// Let every call in a block go to where the functions are now.
fn call(block: &mut Block, now: &[Handle<Function>]) {
    for statement in block.iter_mut() {
        if let Statement::Call { function, .. } = statement {
            *function = now[function.index()];
        }
        for block in blocks_mut(statement) {
            call(block, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::{
            contract::{Found, Ours},
            limits,
        },
        *,
    };
    use nothing_picture::{Shader, Shared};
    use wgpu::naga::valid::{Capabilities, ValidationFlags, Validator};

    fn joined(text: &str, backend: Backend) -> Module {
        let file = "looks/mine.wgsl".into();
        let text = text.to_owned();
        let program = Program::read(Shared::new(Shader { file, text })).unwrap();
        let module = linked(&program, backend);
        validated(&module);
        module
    }

    fn validated(module: &Module) -> ModuleInfo {
        let mut validator = Validator::new(ValidationFlags::all(), Capabilities::empty());
        let info = validator.validate(module);
        info.unwrap_or_else(|error| panic!("{}", error.emit_to_string("").trim()))
    }

    /// Whoever reads a shader has only the number.
    #[test]
    fn our_functions_are_as_large_as_it_says() {
        let text = "fn effect(p: vec2f, color: vec4f) -> vec4f { return source(p) + bounds(); }";
        let module = joined(text, Backend::Vulkan);
        let info = validated(&module);
        let sizes = limits::sizes(&module, &info, &Found::default());
        for ours in Ours::ALL {
            let about = ours.about();
            let mut functions = module.functions.iter().zip(&sizes);
            let stands = functions
                .find(|((_, function), _)| function.name.as_deref() == Some(about.stands))
                .unwrap();
            let size = *stands.1;
            assert!(
                size <= about.size && size * 10 > about.size * 9,
                "{ours:?}: {size}"
            );
        }
    }

    #[test]
    fn whatever_an_author_writes_fits_our_part() {
        for text in [
            "fn effect(p: vec2f, color: vec4f) -> vec4f { return color; }",
            "fn effect(p: vec2f, color: vec4f, much: f32, ink: vec4f) -> vec4f {
                 return mix(source(p + much), ink, color.a);
             }
             fn reach(much: f32, ink: vec4f) -> f32 { return abs(much) + ink.a; }",
            // Both of ours, one of them through another function and in a loop.
            "fn share(p: vec2f) -> vec2f { return (p - bounds().xy) / bounds().zw; }
             fn effect(p: vec2f, color: vec4f) -> vec4f {
                 var sum = vec4f();
                 for (var x = 0.0; x < share(p).x; x += 0.25) { sum += source(share(p + x)); }
                 return sum;
             }",
            // What nobody calls can take what nobody has, see `called`.
            "fn seen(image: texture_2d<f32>, by: sampler, p: vec2f) -> vec4f {
                 let size = vec2f(textureDimensions(image));
                 return textureSampleLevel(image, by, p / size, 0.0) + textureLoad(image, vec2i(p), 0);
             }
             fn turned(p: vec2f) -> vec2f { return p.yx; }
             fn never(p: vec2f) -> vec2f { return turned(p) * mat2x2f(p, p); }
             fn reach() -> f32 { return turned(vec2f(1.0)).x; }
             fn effect(p: vec2f, color: vec4f) -> vec4f { return color; }",
            // Everything that a variable with a list can do, see `spare`.
            "struct Dot { at: vec2f, on: bool }
             struct Row { dots: array<Dot, 3>, turn: mat2x2f, ink: vec3f }
             var<private> kept: array<f32, 3> = array(1.0, 2.0, 3.0);
             var<private> flags: array<bool, 5>;
             var<private> much: f32 = 0.5;
             fn change(row: ptr<function, Row>, i: i32) -> f32 {
                 (*row).dots[i].at.y += 1.0;
                 row.dots[0] = Dot(vec2f(much), flags[i]);
                 return (*row).ink[i];
             }
             fn effect(p: vec2f, color: vec4f) -> vec4f {
                 let i = i32(p.x) % 3;
                 var row: Row;
                 var rows = array(Row(), row);
                 var sizes = array(1.5, 2.5, p.x);
                 var steps = array(1, 2, 3);
                 steps[i] = steps[2] << 1u;
                 rows[1].dots = rows[0].dots;
                 row = rows[i % 2];
                 let all = sizes;
                 for (var k = 0; k < steps[i]; k++) {
                     var now = array(kept, all);
                     let one = &now[1][k % 3];
                     *one = select(-now[0][i], clamp(all[i], 0.0, 1.0), flags[i]);
                     if now[1][i] > 2.0 { kept = now[1]; continue; }
                     switch i { case 1: { sizes[0] += *one; } default: { break; } }
                 }
                 much = change(&row, i);
                 flags[i + 1] = any(row.dots[i].at > p) && row.dots[1].on;
                 let turned = row.turn * p;
                 return color * vec4f(turned.yx, kept[i], f32(bitcast<u32>(sizes[i])));
             }",
            // And whatever can happen to a list of small matrices, see `two_rows`.
            "struct Row { much: f32, turns: array<mat2x2f, 2> }
             const ROW = Row(0.5, array(mat2x2f(), mat2x2f(1.0, 2.0, 3.0, 4.0)));
             fn turned(row: Row, p: vec2f) -> vec2f { return row.turns[1] * p; }
             fn effect(p: vec2f, color: vec4f) -> vec4f {
                 let i = i32(p.x) % 2;
                 var row = Row(p.x, ROW.turns);
                 var sum = turned(row, p);
                 while sum.x < 5.0 {
                     let rows = array(row, ROW);
                     let turns = rows[i].turns;
                     sum += turns[i] * p + rows[1].turns[0][i];
                     row.turns = turns;
                     if sum.y > 2.0 { sum += Row(1.0, rows[0].turns).turns[i] * sum; }
                 }
                 return color * vec4f(sum, 0.0, 1.0);
             }",
            // And whatever can be unpacked, see `unpacked`.
            "fn effect(p: vec2f, color: vec4f) -> vec4f {
                 var all = unpack4x8snorm(u32(p.x));
                 if unpack2x16snorm(bitcast<u32>(all.y)).x < 0.0 { return all; }
                 let two = unpack2x16snorm(u32(p.y)) + unpack4x8unorm(3u).xy;
                 while all.x < two.y { all += unpack4x8snorm(pack4x8snorm(all.yxwz)); }
                 return color * all;
             }",
            // And whatever can be written by index, see `by_index`.
            "struct Row { ink: vec4f, turn: mat3x2f, turns: array<mat2x2f, 2> }
             var<private> kept: array<vec3f, 2>;
             var<private> on: vec3<bool>;
             fn put(ink: ptr<function, vec4f>, row: ptr<function, Row>, i: u32) {
                 (*ink)[i] = 1.0;
                 row.turns[i][1][i] *= 2.0;
                 row.turn[i] = (*ink).xy;
             }
             fn effect(p: vec2f, color: vec4f) -> vec4f {
                 let i = i32(p.x) % 2;
                 var row: Row;
                 var ink = color;
                 for (var k = 0; k < 3; k++) {
                     if k == i { kept[i][k] = ink[k]; continue; }
                     switch k { case 1: { on[k] = true; } default: { row.turn[k].x = p.y; } }
                     let at = &row.turns[i][k];
                     (*at)[i] = p.x;
                     *at = p;
                 }
                 put(&ink, &row, u32(i));
                 let all = &row.ink;
                 (*all)[i] = select(ink.x, kept[1].y, on[i]);
                 return ink * row.ink * row.turns[1][0].xyxy + row.turn[2].xyxy;
             }",
        ] {
            for backend in [Backend::Metal, Backend::Vulkan, Backend::Dx12] {
                joined(text, backend);
            }
        }
    }
}
