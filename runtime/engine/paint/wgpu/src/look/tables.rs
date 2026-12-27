//! Takes tables out of an author's functions.
//!
//! A table is a list that never changes. The library writes it out in the
//! function where it stands, and a constant without a type wherever something
//! names it. For some thousand numbers a graphics card's compiler then takes
//! seconds, and every pixel can hold copies of its own. Outside of all functions
//! a table is there once.
//!
//! It only stands there for whoever looks something up in it, or lets a variable
//! begin with it. All others get it written out, number by number. Metal takes a
//! list from outside as one block. If that becomes a part of something else, the
//! numbers can get lost without a word. A few kinds of lists go wrong out there
//! in any case. That is so on macOS 26 with an M4 Pro. On another system
//! `a_copied_list_keeps_its_numbers` and `a_card_takes_every_list` tell.
mod layout;
mod variables;

pub(super) use variables::settle;

use super::blocks_mut;
use std::collections::HashMap;
use wgpu::naga::{
    Arena, Block, Constant, Expression, Function, Handle, Module, Range, Span, Statement, Type,
    TypeInner, UniqueArena, VectorSize,
    proc::HashableLiteral,
    valid::{FunctionInfo, ModuleInfo},
};

/// Let functions only name their tables, which are constants from now on.
pub(super) fn take_out(module: &mut Module, info: &ModuleInfo) {
    layout::place_parts(module);
    let (mut tables, functions) = Tables::of(module);
    for (_, constant) in tables.constants.iter_mut() {
        if !tables.fit[constant.ty.index()] {
            // The library writes it out then wherever something uses it.
            constant.name = None;
        }
    }
    for (handle, function) in functions.iter_mut() {
        tables.take_out_of(function, &info[handle]);
    }
}

/// What stands outside of functions.
struct Tables<'a> {
    types: &'a UniqueArena<Type>,
    /// Which types can stand there.
    fit: Vec<bool>,
    values: &'a mut Arena<Expression>,
    constants: &'a mut Arena<Constant>,
    /// The values that came from functions, so that none is there twice.
    known: HashMap<Value, Handle<Expression>>,
    /// The constant of each value that has one.
    tables: HashMap<Handle<Expression>, Handle<Constant>>,
    /// The same constants without a name.
    nameless: HashMap<Handle<Constant>, Handle<Constant>>,
}

/// A value that never changes, by its parts.
#[derive(PartialEq, Eq, Hash)]
enum Value {
    Number(HashableLiteral),
    Zero(Handle<Type>),
    Same(VectorSize, Handle<Expression>),
    Whole(Handle<Type>, Vec<Handle<Expression>>),
}

impl Tables<'_> {
    /// Those of a module, and its functions.
    fn of(module: &mut Module) -> (Tables<'_>, &mut Arena<Function>) {
        let constants = module.constants.iter();
        let tables = Tables {
            types: &module.types,
            fit: layout::fit(&module.types),
            known: HashMap::new(),
            tables: constants.map(|(at, it)| (it.init, at)).collect(),
            nameless: HashMap::new(),
            values: &mut module.global_expressions,
            constants: &mut module.constants,
        };
        (tables, &mut module.functions)
    }

    fn take_out_of(&mut self, function: &mut Function, info: &FunctionInfo) {
        let expressions = &mut function.expressions;
        let outside = self.outside(expressions);
        // How often something is looked up in each value, or a variable begins
        // with it.
        let mut fine = vec![0; outside.len()];
        let bases = expressions.iter().filter_map(|(_, it)| match it {
            Expression::Access { base, .. } | Expression::AccessIndex { base, .. } => Some(*base),
            _ => None,
        });
        let first = function.local_variables.iter();
        let first = first.filter_map(|(_, variable)| variable.init);
        bases.chain(first).for_each(|it| fine[it.index()] += 1);
        let uses = expressions.iter().map(|(it, _)| info[it].ref_count);
        let mut uses: Vec<_> = uses.collect();
        let mut is_out = vec![false; uses.len()];
        // Whatever uses a value stands behind it, so that comes first.
        for (handle, expression, span) in expressions.iter_mut_span().rev() {
            let at = handle.index();
            let Some(value) = outside[at] else {
                continue;
            };
            // What only tables are made of goes with them.
            if uses[at] > 0 {
                let list = info[handle].ty.handle().filter(|ty| self.is_list(*ty));
                let table = list.filter(|ty| self.fit[ty.index()] && uses[at] == fine[at]);
                if let Some(ty) = table {
                    let table = Expression::Constant(self.table(value, ty, *span));
                    leave(&mut uses, &std::mem::replace(expression, table));
                    is_out[at] = true;
                } else if let (Some(_), Expression::Constant(constant)) = (list, expression) {
                    *constant = self.without_name(*constant, *span);
                }
                continue;
            }
            leave(&mut uses, expression);
            is_out[at] = true;
        }
        leave_out(&mut function.body, &is_out);
    }

    fn is_list(&self, ty: Handle<Type>) -> bool {
        let inner = &self.types[ty].inner;
        matches!(inner, TypeInner::Array { .. } | TypeInner::Struct { .. })
    }

    /// The same values outside of functions, of all those that never change.
    fn outside(&mut self, expressions: &Arena<Expression>) -> Vec<Option<Handle<Expression>>> {
        let mut outside = Vec::with_capacity(expressions.len());
        for (_, expression) in expressions.iter() {
            outside.push(self.one_outside(expression.clone(), &outside));
        }
        outside
    }

    /// The same for one of them. That is known of everything before it.
    fn one_outside(
        &mut self,
        mut expression: Expression,
        before: &[Option<Handle<Expression>>],
    ) -> Option<Handle<Expression>> {
        let value = match &mut expression {
            Expression::Constant(constant) => return Some(self.constants[*constant].init),
            Expression::Literal(number) => Value::Number((*number).into()),
            Expression::ZeroValue(ty) => Value::Zero(*ty),
            Expression::Splat { size, value } => {
                *value = before[value.index()]?;
                Value::Same(*size, *value)
            }
            Expression::Compose { ty, components } => {
                for part in &mut *components {
                    *part = before[part.index()]?;
                }
                Value::Whole(*ty, components.clone())
            }
            _ => return None,
        };
        let known = self.known.entry(value);
        Some(*known.or_insert_with(|| self.values.append(expression, Span::UNDEFINED)))
    }

    fn table(
        &mut self,
        init: Handle<Expression>,
        ty: Handle<Type>,
        span: Span,
    ) -> Handle<Constant> {
        // With a name the library doesn't write it out wherever it is used.
        let name = Some("table".to_owned());
        let constant = Constant { name, ty, init };
        let table = self.tables.entry(init);
        *table.or_insert_with(|| self.constants.append(constant, span))
    }

    /// The same constant for whoever gets it written out.
    fn without_name(&mut self, constant: Handle<Constant>, span: Span) -> Handle<Constant> {
        if self.constants[constant].name.is_none() {
            return constant;
        }
        let nameless = self.nameless.entry(constant);
        *nameless.or_insert_with(|| {
            let same = self.constants[constant].clone();
            self.constants.append(Constant { name: None, ..same }, span)
        })
    }
}

/// Count that a function doesn't make a value any more out of its parts.
fn leave(uses: &mut [usize], value: &Expression) {
    match value {
        Expression::Compose { components, .. } => {
            components.iter().for_each(|part| uses[part.index()] -= 1);
        }
        Expression::Splat { value, .. } => uses[value.index()] -= 1,
        _ => {}
    }
}

/// A constant is there from the start, so no statement works it out or stores
/// it.
fn leave_out(block: &mut Block, is_out: &[bool]) {
    let mut rest = Block::with_capacity(block.len());
    for (mut statement, span) in std::mem::take(block).span_into_iter() {
        for block in blocks_mut(&mut statement) {
            leave_out(block, is_out);
        }
        match &statement {
            // The library leaves these behind where nobody uses a value.
            Statement::Emit(range) if range.clone().next().is_none() => {}
            Statement::Emit(range) if range.clone().any(|it| is_out[it.index()]) => {
                for it in range.clone().filter(|it| !is_out[it.index()]) {
                    rest.push(Statement::Emit(Range::new_from_bounds(it, it)), span);
                }
            }
            Statement::Store { pointer, .. } if is_out[pointer.index()] => {}
            _ => rest.push(statement, span),
        }
    }
    *block = rest;
}

#[cfg(test)]
mod tests {
    use super::super::Program;
    use nothing_picture::{Shader, Shared};
    use wgpu::naga::{Expression, Statement, TypeInner};

    pub(super) fn program(text: &str) -> Program {
        let text =
            format!("fn effect(p: vec2f, color: vec4f) -> vec4f {{ return color; }}\n{text}");
        let file = "looks/mine.wgsl".into();
        Program::read(Shared::new(Shader { file, text })).unwrap()
    }

    pub(super) fn is_list(inner: &TypeInner) -> bool {
        matches!(inner, TypeInner::Array { .. } | TypeInner::Struct { .. })
    }

    /// How many lists stand outside of functions, and how many are built by a
    /// statement.
    pub(super) fn lists(program: &Program) -> (usize, usize) {
        let types = &program.module.types;
        // One without a name doesn't stand there.
        let constants = program.module.constants.iter();
        let constants = constants.filter(|(_, it)| it.name.is_some());
        let outside = constants.filter(|(_, it)| is_list(&types[it.ty].inner));
        let mut built = 0;
        for (handle, function) in program.module.functions.iter() {
            let info = &program.info[handle];
            super::super::statements(&function.body, &mut |statement, _| {
                if let Statement::Emit(values) = statement {
                    built += (values.clone())
                        .filter(|it| {
                            matches!(function.expressions[*it], Expression::Compose { .. })
                        })
                        .filter(|it| is_list(info[*it].ty.inner_with(types)))
                        .count();
                }
            });
        }
        (outside.count(), built)
    }

    #[test]
    fn a_table_stands_there_once() {
        for (text, expected) in [
            // However it is written.
            ("fn reach() -> f32 { let a = array(1.5, 2.5); let i = 1; return a[i]; }", 2.5),
            ("fn reach() -> f32 { var a = array(1.5, 2.5); let i = 1; return a[i]; }", 2.5),
            ("const A = array(1.5, 2.5); fn reach() -> f32 { let i = 1; return A[i]; }", 2.5),
            (
                "const A: array<f32, 2> = array(1.5, 2.5);
                 fn reach() -> f32 { let i = 1; let a = A; return A[i] + a[i]; }",
                5.,
            ),
            // However often.
            (
                "const A = array(1.5, 2.5);
                 fn pick(i: i32) -> f32 { let a = A; return a[i] + A[i] + A[0]; }
                 fn reach() -> f32 { var b = A; let i = 1; b[i] = 0.5; return pick(i) + b[i] + b[0]; }",
                8.5,
            ),
            // The rows of one that is there as a whole don't stand there again.
            (
                "const A = array(1.5, 2.5);
                 fn reach() -> f32 { let i = 1; return array(A, array(3.5, 4.5))[i][i]; }",
                4.5,
            ),
            ("struct S { a: f32, b: vec2f } fn reach() -> f32 { var s = S(1.0, vec2f(7.0)); return s.b.y; }", 7.),
            ("fn reach() -> f32 { let a = array<f32, 60000>(); let i = 3; return a[i] + 1.0; }", 1.),
            // Whatever is in it.
            (
                "struct S { a: f32, b: vec3f, c: i32 }
                 fn reach() -> f32 {
                     let i = 1; let a = array(S(), S(1.0, vec3f(6.0), 7));
                     return a[i].a + a[i].b[i] + f32(a[i].c);
                 }",
                14.,
            ),
            (
                "fn reach() -> f32 {
                     let i = 1; return select(1.0, 2.0, array(true, true, false, true, false)[i + 2]);
                 }",
                2.,
            ),
        ] {
            let program = program(text);
            assert_eq!(lists(&program), (1, 0), "{text}");
            assert_eq!(program.reach(&[]), Ok(expected), "{text}");
        }
    }

    #[test]
    fn what_changes_stays_in_its_function() {
        let program = program(
            "const A = array<f32, 2>(1.5, 2.5);
             fn give(x: f32) -> f32 { let i = 1; return array(A, array(x, 3.5))[i][0]; }
             fn reach() -> f32 { return give(4.0); }",
        );
        assert_eq!(lists(&program), (1, 2));
        assert_eq!(program.reach(&[]), Ok(4.));
    }

    /// Whoever copies a list gets each number by itself. Metal can lose those of
    /// one that stands outside.
    #[test]
    fn nobody_copies_a_list_from_outside() {
        let shared = "const LIST = array<f32, 2>(1.5, 2.5);
            struct Row { much: f32, list: array<f32, 2> }
            fn take(a: array<f32, 2>, i: i32) -> f32 { return a[i]; }
            fn give() -> array<f32, 2> { return LIST; }";
        for (body, is_there) in [
            ("return LIST[i];", true),
            ("let a = LIST; return a[i] + a[0] - a[0];", true),
            ("return array(LIST, LIST)[i][i];", true),
            // It is the first value of a whole variable.
            ("var a = LIST; a[0] = 9.0; return a[i];", true),
            // It is the only value of one.
            ("var a: array<f32, 2>; a = LIST; return a[i];", true),
            ("return take(LIST, i);", false),
            ("return give()[i];", false),
            (
                "var a: array<f32, 2>; a = LIST; a[0] = 9.0; return a[i];",
                false,
            ),
            ("var a: Row; a.list = LIST; return a.list[i];", false),
            (
                "var a: Row; a.list = array<f32, 2>(1.5, 2.5); return a.list[i];",
                false,
            ),
            (
                "let x = f32(i); return array(LIST, array(x, 3.5))[i - 1][i];",
                false,
            ),
            ("let a = LIST; return take(a, i) + a[0] - a[0];", false),
        ] {
            let program = program(&format!(
                "{shared} fn reach() -> f32 {{ let i = 1; {body} }}"
            ));
            let module = &program.module;
            let reach = program.reach.as_ref().unwrap().function;
            let named = |expression: &Expression| match expression {
                Expression::Constant(it) => {
                    let constant = &module.constants[*it];
                    constant.name.is_some() && is_list(&module.types[constant.ty].inner)
                }
                _ => false,
            };
            let mut all = module.functions[reach].expressions.iter();
            assert_eq!(all.any(|(_, it)| named(it)), is_there, "{body}");
            assert_eq!(program.reach(&[]), Ok(2.5), "{body}");
        }
    }

    /// Metal goes wrong with these outside of functions.
    #[test]
    fn a_list_that_needs_its_function_stays_there() {
        for (list, part, outside, built) in [
            (
                "array(array(true, true, false), array(false, true, true))",
                "[i][2]",
                0,
                3,
            ),
            (
                "array(Row(), Row(2.0, array(vec2(true, false), vec2(false, true))))",
                "[i].on[i].y",
                0,
                3,
            ),
            ("array(Mark(), Mark(2.0, true))", "[i].on", 0, 2),
            (
                "array(mat2x2f(), mat2x2f(1.0, 2.0, 3.0, 4.0))",
                "[i][i].x == 3.0",
                0,
                1,
            ),
            (
                "array(Turned(), Turned(2.0, mat2x2f(1.0, 0.0, 0.0, 1.0)))",
                "[i].turn[i].y == 1.0",
                0,
                2,
            ),
            (
                "array(Both(), Both(array(1.0, 1.0), Turned(2.0, mat2x2f())))",
                "[i].turned.much == 2.0",
                0,
                4,
            ),
        ] {
            let shared = "struct Mark { much: f32, on: bool }
                struct Row { much: f32, on: array<vec2<bool>, 2> }
                struct Turned { much: f32, turn: mat2x2f }
                struct Both { much: array<f32, 2>, turned: Turned }";
            let reach = "fn reach() -> f32 { let i = 1; ";
            let inside = program(&format!(
                "{shared} {reach} let list = {list}; return select(0.0, 1.0, list{part}); }}"
            ));
            assert_eq!(lists(&inside), (outside, built), "{list}");
            // An author's constant goes there.
            let constant = program(&format!(
                "{shared} const LIST = {list}; {reach} return select(0.0, 1.0, LIST{part}); }}"
            ));
            assert_eq!(lists(&constant), (0, 0), "{list}");
            for program in [inside, constant] {
                assert_eq!(program.reach(&[]), Ok(1.), "{list}");
            }
        }
    }

    /// What nobody asks for takes no time.
    #[test]
    fn one_number_of_a_table_costs_no_more_than_a_number() {
        let steps = |body: &str| {
            let text = format!(
                "const INKS = array<vec4f, 256>({});
                 fn effect(p: vec2f, color: vec4f) -> vec4f {{ {body} }}",
                "vec4f(0.1, 0.2, 0.3, 1.0), ".repeat(256)
            );
            let file = "looks/mine.wgsl".into();
            let program = Program::read(Shared::new(Shader { file, text })).unwrap();
            program.cost(&[], [0.; 4], [[0.; 2]]).unwrap().steps
        };
        let plain = steps("return color * 0.5;");
        assert!(steps("return INKS[3] * 0.5;") <= plain + 10);
        assert!(steps("return INKS[i32(p.x)] * 0.5;") <= plain + 20);
        // Many noise functions keep their table like that.
        assert!(steps("var inks = INKS; return inks[i32(p.x)] * 0.5;") <= plain + 20);
        assert!(steps("var inks = INKS; inks[0] = color; return inks[1];") > plain + 1000);
    }
}
