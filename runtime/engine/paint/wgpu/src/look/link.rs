//! Puts an author's functions and our part of the shader together.
//!
//! Each of the two is read by itself, and they only meet as modules. So their
//! names never get in each other's way, whatever an author chooses. And a
//! mistake is always one in the author's own text, with its own lines.
use super::{Control, Kind, Program, stop};
use std::fmt::Write;
use wgpu::naga::{
    Arena, Block, Constant, EntryPoint, Expression, Function, GlobalVariable, Handle, Module, Span,
    Statement, Type, TypeInner, front::wgsl,
};

const OURS: &str = concat!(
    include_str!("../shaders/works.wgsl"),
    include_str!("../shaders/light.wgsl"),
    include_str!("../shaders/look.wgsl"),
);

/// So many rows about the input come before the ones of the controls.
pub(super) const ROWS: usize = 3;

/// A module with the entry points of `look.wgsl` that calls the author's
/// functions.
pub(super) fn linked(program: &Program) -> Module {
    let ours = ours(program.controls());
    let mut module = program.module.clone();
    let mut theirs = module.functions.take();
    let mut now = Now::default();
    now.move_things(&ours, program.left, &mut module);

    // A function can only call those before it. So the author's stand between the
    // one that they call and those that call them.
    for (_, function) in ours.functions.iter() {
        let handle = match function.name.as_deref() {
            Some("effect") => {
                let nearby = now.function(&ours, "nearby");
                let theirs = move_theirs(theirs.take(), nearby, &mut module);
                theirs[program.effect.index()]
            }
            Some("begin") => {
                let begin = begin(program, &mut module.constants);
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

/// Our part, with a function in the author's place that takes the same inputs.
fn ours(controls: &[Control]) -> Module {
    let (mut inputs, mut values) = (String::new(), String::new());
    for (row, control) in controls.iter().enumerate() {
        let (ty, part) = match control.kind {
            Kind::Number => ("f32", ".x"),
            Kind::Color => ("vec4f", ""),
        };
        let row = ROWS + row;
        // Writing into a string always works.
        let _ = write!(inputs, ", input_{row}: {ty}");
        let _ = write!(values, ", numbers[about.rows + {row}u]{part}");
    }
    let read = stop::READ;
    let text = format!(
        "{OURS}
        const READ: u32 = {read};
        fn effect(p: vec2f, color: vec4f{inputs}) -> vec4f {{ return color; }}
        fn asked(p: vec2f, color: vec4f) -> vec4f {{ return effect(p, color{values}); }}"
    );
    wgsl::parse_str(&text)
        .unwrap_or_else(|error| panic!("our part of a shader: {}", error.emit_to_string(&text)))
}

/// Gives each of the author's variables outside of functions its first value.
/// One point must not find what another one has left. Only what they can take is
/// for all of them together.
fn begin(program: &Program, constants: &mut Arena<Constant>) -> Function {
    let mut function = Function::default();
    let variables = program.module.global_variables.iter();
    for (handle, variable) in variables.filter(|(handle, _)| *handle != program.left) {
        let GlobalVariable { ty, init, .. } = *variable;
        let value = match init {
            Some(init) => {
                let name = None;
                let constant = constants.append(Constant { name, ty, init }, Span::UNDEFINED);
                Expression::Constant(constant)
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
            match &mut ty.inner {
                TypeInner::Array { base, .. } | TypeInner::Pointer { base, .. } => {
                    *base = self.types[base.index()];
                }
                TypeInner::Struct { members, .. } => {
                    for member in members {
                        member.ty = self.types[member.ty.index()];
                    }
                }
                _ => {}
            }
            self.types.push(to.types.insert(ty, Span::UNDEFINED));
        }
        for (_, expression) in ours.global_expressions.iter() {
            let mut expression = expression.clone();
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

    /// Whatever an expression names outside of its function.
    fn move_names(&self, expression: &mut Expression) {
        match expression {
            Expression::Constant(constant) => *constant = self.constants[constant.index()],
            Expression::GlobalVariable(variable) => *variable = self.variables[variable.index()],
            Expression::ZeroValue(ty)
            | Expression::Compose { ty, .. }
            | Expression::Bitcast { ty, .. }
            | Expression::AtomicResult { ty, .. } => *ty = self.types[ty.index()],
            Expression::CallResult(function) => *function = self.functions[function.index()],
            _ => {}
        }
    }

    /// A function of ours, with everything that it names.
    fn moved(&self, mut function: Function) -> Function {
        let ty = |ty: &mut Handle<Type>| *ty = self.types[ty.index()];
        function.arguments.iter_mut().for_each(|it| ty(&mut it.ty));
        function.result.iter_mut().for_each(|it| ty(&mut it.ty));
        for (_, variable) in function.local_variables.iter_mut() {
            ty(&mut variable.ty);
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

/// Add the author's functions, which call `nearby` in place of `source`. The
/// answer is where they are now, by their old numbers.
fn move_theirs(
    mut theirs: Arena<Function>,
    nearby: Handle<Function>,
    to: &mut Module,
) -> Vec<Handle<Function>> {
    let mut now = Vec::new();
    for (_, mut function, span) in theirs.drain() {
        if function.name.as_deref() == Some("source") {
            now.push(nearby);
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
        match statement {
            Statement::Call { function, .. } => *function = now[function.index()],
            Statement::Block(block) => call(block, now),
            Statement::If { accept, reject, .. } => {
                call(accept, now);
                call(reject, now);
            }
            Statement::Switch { cases, .. } => {
                cases.iter_mut().for_each(|case| call(&mut case.body, now));
            }
            Statement::Loop {
                body, continuing, ..
            } => {
                call(body, now);
                call(continuing, now);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{super::limits, *};
    use nothing_picture::{Shader, Shared};
    use wgpu::naga::valid::{Capabilities, ValidationFlags, Validator};

    fn joined(text: &str) -> Module {
        let file = "looks/mine.wgsl".into();
        let text = text.to_owned();
        let module = linked(&Program::read(Shared::new(Shader { file, text })).unwrap());
        let mut validator = Validator::new(ValidationFlags::all(), Capabilities::empty());
        if let Err(error) = validator.validate(&module) {
            panic!("{}", error.emit_to_string("").trim());
        }
        module
    }

    /// The size of `source` stands in the limits, for those who have no graphics
    /// card.
    #[test]
    fn a_read_is_as_large_as_the_limits_say() {
        let module = joined("fn effect(p: vec2f, color: vec4f) -> vec4f { return source(p); }");
        let mut functions = module.functions.iter().zip(limits::sizes(&module));
        let nearby = functions
            .find(|((_, function), _)| function.name.as_deref() == Some("nearby"))
            .unwrap();
        let size = nearby.1;
        assert!(
            size <= limits::SOURCE && size > limits::SOURCE / 10 * 9,
            "{size}"
        );
    }

    #[test]
    fn whatever_an_author_writes_fits_our_part() {
        for text in [
            "fn effect(p: vec2f, color: vec4f) -> vec4f { return color; }",
            "fn effect(p: vec2f, color: vec4f, much: f32, ink: vec4f) -> vec4f {
                 return mix(source(p + much), ink, color.a);
             }
             fn reach(much: f32, ink: vec4f) -> f32 { return abs(much) + ink.a; }",
        ] {
            joined(text);
        }
    }
}
