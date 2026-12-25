//! Takes tables out of an author's functions.
//!
//! A table is a list that never changes. The library writes it out in the
//! function where it stands, and a constant without a type wherever something
//! names it. For some thousand numbers a graphics card's compiler then takes
//! seconds, and every pixel can hold copies of its own. Outside of all functions
//! a table is there once. The few that Metal doesn't take there stay where they
//! are.
use super::blocks;
use std::collections::HashMap;
use wgpu::naga::{
    Arena, Block, Constant, Expression, Function, Handle, Module, Range, Span, Statement, Type,
    TypeInner, UniqueArena, VectorSize,
    proc::HashableLiteral,
    valid::{FunctionInfo, ModuleInfo},
};

/// Let functions only name their tables, which are constants from now on.
pub(super) fn take_out(module: &mut Module, info: &ModuleInfo) {
    let mut tables = Tables {
        fit: fit(&module.types),
        types: &module.types,
        known: HashMap::new(),
        tables: (module.constants.iter())
            .map(|(handle, constant)| (constant.init, handle))
            .collect(),
        values: &mut module.global_expressions,
        constants: &mut module.constants,
    };
    for (handle, function) in module.functions.iter_mut() {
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
    fn take_out_of(&mut self, function: &mut Function, info: &FunctionInfo) {
        let expressions = &mut function.expressions;
        let mut outside = Vec::with_capacity(expressions.len());
        for (_, expression) in expressions.iter() {
            outside.push(self.outside(expression.clone(), &outside));
        }
        let uses = expressions.iter().map(|(it, _)| info[it].ref_count);
        let mut uses: Vec<_> = uses.collect();
        let mut is_out = vec![false; uses.len()];
        // Whatever uses a value stands behind it, so that comes first.
        for (handle, expression, span) in expressions.iter_mut_span().rev() {
            let (at, ty) = (handle.index(), &info[handle].ty);
            let Some(value) = outside[at] else {
                continue;
            };
            let list = ty.handle().filter(|ty| {
                let inner = &self.types[*ty].inner;
                let is_list = matches!(inner, TypeInner::Array { .. } | TypeInner::Struct { .. });
                is_list && self.fit[ty.index()]
            });
            // What only tables are made of goes with them.
            if list.is_none() && uses[at] > 0 {
                continue;
            }
            is_out[at] = true;
            match expression {
                Expression::Compose { components, .. } => {
                    components.iter().for_each(|part| uses[part.index()] -= 1);
                }
                Expression::Splat { value, .. } => uses[value.index()] -= 1,
                _ => {}
            }
            if let (Some(ty), true) = (list, uses[at] > 0) {
                *expression = Expression::Constant(self.table(value, ty, *span));
            }
        }
        leave_out(&mut function.body, &is_out);
    }

    /// The same value outside of functions, if it never changes. That is known
    /// of everything before it.
    fn outside(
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
}

/// Which types a constant can have on every graphics card. Metal wants to know all
/// of its bytes beforehand. It doesn't for a matrix in a list, or for a row of
/// three in a structure.
fn fit(types: &UniqueArena<Type>) -> Vec<bool> {
    let mut fit: Vec<bool> = Vec::with_capacity(types.len());
    // One only has parts that stand before it.
    for (_, ty) in types.iter() {
        fit.push(match &ty.inner {
            TypeInner::Scalar(_) | TypeInner::Vector { .. } => true,
            TypeInner::Array { base, .. } => fit[base.index()],
            TypeInner::Struct { members, .. } => members.iter().all(|part| {
                let size = VectorSize::Tri;
                let is_three = matches!(types[part.ty].inner, TypeInner::Vector { size: it, .. } if it == size);
                fit[part.ty.index()] && !is_three
            }),
            _ => false,
        });
    }
    fit
}

/// A constant is there from the start, so no statement works it out.
fn leave_out(block: &mut Block, is_out: &[bool]) {
    let mut rest = Block::with_capacity(block.len());
    for (mut statement, span) in std::mem::take(block).span_into_iter() {
        for block in blocks(&mut statement) {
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

    fn program(text: &str) -> Program {
        let text =
            format!("fn effect(p: vec2f, color: vec4f) -> vec4f {{ return color; }}\n{text}");
        let file = "looks/mine.wgsl".into();
        Program::read(Shared::new(Shader { file, text })).unwrap()
    }

    /// How many lists stand outside of functions, and how many are built by a
    /// statement.
    fn lists(program: &Program) -> (usize, usize) {
        let types = &program.module.types;
        let is_list =
            |inner: &TypeInner| matches!(inner, TypeInner::Array { .. } | TypeInner::Struct { .. });
        let constants = program.module.constants.iter();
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

    /// Metal refuses these outside of functions.
    #[test]
    fn a_list_that_needs_its_function_stays_there() {
        for (list, outside, built) in [
            (
                "array(mat3x3f(), mat3x3f(vec3f(1.0), vec3f(2.0), vec3f(3.0)))",
                0,
                1,
            ),
            (
                "array(Turned(2.0, mat2x2f(1.0, 0.0, 0.0, 1.0)), Turned())",
                0,
                2,
            ),
            (
                "array(Row(2.0, vec3f(1.0), 3.0), Row(1.0, vec3f(3.0), 2.0))",
                0,
                3,
            ),
            // Its numbers can go.
            (
                "array(Both(array(1.0, 1.0), Turned(2.0, mat2x2f())), Both())",
                1,
                3,
            ),
        ] {
            let program = program(&format!(
                "struct Turned {{ much: f32, turn: mat2x2f }}
                 struct Row {{ much: f32, row: vec3f, more: f32 }}
                 struct Both {{ much: array<f32, 2>, turned: Turned }}
                 fn reach() -> f32 {{ let i = 1; let list = {list}; let one = list[i]; return 1.0; }}"
            ));
            assert_eq!(lists(&program), (outside, built), "{list}");
            assert_eq!(program.reach(&[]), Ok(1.), "{list}");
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
            program.cost(&[], [[0.; 2]]).unwrap().steps
        };
        let plain = steps("return color * 0.5;");
        assert!(steps("return INKS[3] * 0.5;") <= plain + 10);
        assert!(steps("return INKS[i32(p.x)] * 0.5;") <= plain + 20);
    }
}
