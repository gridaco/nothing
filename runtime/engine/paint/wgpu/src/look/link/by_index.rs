//! Writes where an author writes one part of something by index, for Windows.
//!
//! In `color[i] = 1.0` only the shader itself knows which number is meant.
//! Windows' compiler can write into a list like that, and refuses two other
//! things:
//!
//! - A vector or a matrix. So each of its parts is written here, with the new
//!   value or with the one that it has.
//! - A list that a structure holds. It is copied, written, and put back. Chrome
//!   does the same there.
//!
//! And if a structure gets a whole matrix with two rows, what the library writes
//! for Direct3D changes only a copy of it. So its columns are written here, one
//! after the other.
//!
//! `a_card_writes_by_index` and `a_card_takes_small_matrices` tell whether that
//! comes out right.
use super::super::blocks_mut;
use std::{
    collections::HashMap,
    mem::{replace, take},
};
use wgpu::naga::{
    Arena, BinaryOperator, Block, Expression, FunctionArgument, GlobalVariable, Handle, Literal,
    LocalVariable, MathFunction, Module, Range, Scalar, Span, Statement, Type, TypeInner,
    UniqueArena, VectorSize, proc::TypeResolution,
};

/// Let every function of a module write like that.
pub(super) fn write(module: &mut Module) {
    let numbers = [VectorSize::Bi, VectorSize::Tri, VectorSize::Quad].map(|size| {
        let scalar = Scalar::U32;
        let inner = TypeInner::Vector { size, scalar };
        (module.types).insert(Type { name: None, inner }, Span::UNDEFINED)
    });
    for (_, function) in module.functions.iter_mut() {
        let mut writer = Writer {
            types: &module.types,
            numbers,
            outside: &module.global_variables,
            inputs: &function.arguments,
            inside: &mut function.local_variables,
            copies: HashMap::new(),
            expressions: &mut function.expressions,
            block: Block::new(),
        };
        writer.go_through(&mut function.body);
    }
}

struct Writer<'a> {
    types: &'a UniqueArena<Type>,
    /// The types of two, three and four whole numbers.
    numbers: [Handle<Type>; 3],
    outside: &'a Arena<GlobalVariable>,
    inputs: &'a [FunctionArgument],
    inside: &'a mut Arena<LocalVariable>,
    /// Where a list of each type goes while something is written into it.
    copies: HashMap<Handle<Type>, Handle<LocalVariable>>,
    expressions: &'a mut Arena<Expression>,
    /// What stands in the block that it goes through, up to here.
    block: Block,
}

impl Writer<'_> {
    fn go_through(&mut self, block: &mut Block) {
        let around = take(&mut self.block);
        for (mut statement, span) in take(block).span_into_iter() {
            for block in blocks_mut(&mut statement) {
                self.go_through(block);
            }
            match statement {
                Statement::Store { pointer, value } => self.store(pointer, value, span),
                _ => self.block.push(statement, span),
            }
        }
        *block = replace(&mut self.block, around);
    }

    /// Write a value where a pointer leads.
    fn store(&mut self, pointer: Handle<Expression>, value: Handle<Expression>, span: Span) {
        if let Some(list) = self.held_list(pointer) {
            return self.store_in_copy(list, pointer, value, span);
        }
        let Some((base, is_by_index)) = self.whole(pointer) else {
            return self.block.push(Statement::Store { pointer, value }, span);
        };
        match *self.behind(base).inner_with(self.types) {
            TypeInner::Matrix { columns, .. } if is_by_index => {
                let which = self.which(pointer, columns);
                for index in 0..columns as u32 {
                    let pointer = self.add(Expression::AccessIndex { base, index });
                    let this = self.add(number(index));
                    let value = self.new_or_old(this, which, value, pointer);
                    self.block.push(Statement::Store { pointer, value }, span);
                }
            }
            TypeInner::Vector { size, .. } if is_by_index || self.is_column_by_index(base) => {
                let which = self.which(pointer, size);
                let all = (0..size as u32).map(|index| self.add(number(index)));
                let all = Expression::Compose {
                    components: all.collect(),
                    ty: self.numbers[size as usize - VectorSize::Bi as usize],
                };
                let all = self.add(all);
                let [which, value] =
                    [which, value].map(|value| self.add(Expression::Splat { size, value }));
                let value = self.new_or_old(all, which, value, base);
                self.store(base, value, span);
            }
            TypeInner::Struct { .. } => match *self.behind(pointer).inner_with(self.types) {
                TypeInner::Matrix {
                    columns,
                    rows: VectorSize::Bi,
                    ..
                } => self.store_columns(columns, pointer, value, span),
                _ => self.block.push(Statement::Store { pointer, value }, span),
            },
            _ => self.block.push(Statement::Store { pointer, value }, span),
        }
    }

    /// Write a matrix one column after the other.
    fn store_columns(
        &mut self,
        columns: VectorSize,
        pointer: Handle<Expression>,
        value: Handle<Expression>,
        span: Span,
    ) {
        for index in 0..columns as u32 {
            let [pointer, value] =
                [pointer, value].map(|base| self.add(Expression::AccessIndex { base, index }));
            self.block.push(Statement::Store { pointer, value }, span);
        }
    }

    /// Write where a pointer leads through a list, by way of a copy of that.
    fn store_in_copy(
        &mut self,
        list: Handle<Expression>,
        pointer: Handle<Expression>,
        value: Handle<Expression>,
        span: Span,
    ) {
        let ty = self.behind(list).handle();
        let ty = ty.expect("the type of a part of a structure has a place");
        let copy = self.copies.entry(ty).or_insert_with(|| {
            let variable = LocalVariable {
                name: None,
                ty,
                init: None,
            };
            self.inside.append(variable, Span::UNDEFINED)
        });
        let copy = Expression::LocalVariable(*copy);
        let copy = self.add(copy);
        self.copy(list, copy, span);
        let part = self.led_from(pointer, list, copy);
        self.store(part, value, span);
        self.copy(copy, list, span);
    }

    fn copy(&mut self, from: Handle<Expression>, to: Handle<Expression>, span: Span) {
        let value = self.add(Expression::Load { pointer: from });
        let store = Statement::Store { pointer: to, value };
        self.block.push(store, span);
    }

    /// Lead to the same part of another list.
    fn led_from(
        &mut self,
        pointer: Handle<Expression>,
        list: Handle<Expression>,
        other: Handle<Expression>,
    ) -> Handle<Expression> {
        if pointer == list {
            return other;
        }
        let (whole, _) = self.whole(pointer).expect("it leads through the list");
        let whole = self.led_from(whole, list, other);
        let mut expression = self.expressions[pointer].clone();
        if let Expression::Access { base, .. } | Expression::AccessIndex { base, .. } =
            &mut expression
        {
            *base = whole;
        }
        self.add(expression)
    }

    /// The first list that a pointer goes through by index, if a structure holds
    /// it. The compiler takes everything that such a list holds itself.
    fn held_list(&self, mut pointer: Handle<Expression>) -> Option<Handle<Expression>> {
        let (mut list, mut is_held) = (None, false);
        while let Some((whole, is_by_index)) = self.whole(pointer) {
            match self.behind(whole).inner_with(self.types) {
                TypeInner::Array { .. } if is_by_index => (list, is_held) = (Some(whole), false),
                TypeInner::Struct { .. } => is_held = true,
                _ => {}
            }
            pointer = whole;
        }
        list.filter(|_| is_held)
    }

    /// What a pointer leads to a part of, and whether it finds that by index.
    fn whole(&self, pointer: Handle<Expression>) -> Option<(Handle<Expression>, bool)> {
        match self.expressions[pointer] {
            Expression::Access { base, .. } => Some((base, true)),
            Expression::AccessIndex { base, .. } => Some((base, false)),
            _ => None,
        }
    }

    /// Whether a pointer leads to a column that is found by index.
    fn is_column_by_index(&self, pointer: Handle<Expression>) -> bool {
        let Some((base, true)) = self.whole(pointer) else {
            return false;
        };
        let whole = self.behind(base);
        matches!(whole.inner_with(self.types), TypeInner::Matrix { .. })
    }

    /// The type of what a pointer leads to.
    fn behind(&self, pointer: Handle<Expression>) -> TypeResolution {
        let (base, index) = match self.expressions[pointer] {
            Expression::LocalVariable(variable) => {
                return TypeResolution::Handle(self.inside[variable].ty);
            }
            Expression::GlobalVariable(variable) => {
                return TypeResolution::Handle(self.outside[variable].ty);
            }
            Expression::FunctionArgument(input) => {
                let input = &self.types[self.inputs[input as usize].ty].inner;
                return input.pointer_base_type().expect("it is a pointer");
            }
            // All parts of what has an index are the same.
            Expression::Access { base, .. } => (base, 0),
            Expression::AccessIndex { base, index } => (base, index as usize),
            _ => unreachable!("an author has no other pointers"),
        };
        let whole = self.behind(base);
        let part = whole.inner_with(self.types).component_type(index);
        part.expect("a part of something that has parts")
    }

    /// Which of so many parts a pointer leads to. Past the end it is the last.
    fn which(&mut self, pointer: Handle<Expression>, parts: VectorSize) -> Handle<Expression> {
        let index = match self.expressions[pointer] {
            Expression::Access { index, .. } => index,
            Expression::AccessIndex { index, .. } => return self.add(number(index)),
            _ => unreachable!("this is a part of something"),
        };
        let target = Scalar::U32;
        let index = self.add(Expression::As {
            expr: index,
            target,
        });
        let last = self.add(number(parts as u32 - 1));
        self.add(Expression::Math {
            fun: MathFunction::Min,
            arg: index,
            arg1: Some(last),
            arg2: None,
            arg3: None,
        })
    }

    /// The new value if this is the one, or what is there. If these are vectors,
    /// that goes for each of their numbers.
    fn new_or_old(
        &mut self,
        this: Handle<Expression>,
        which: Handle<Expression>,
        new: Handle<Expression>,
        pointer: Handle<Expression>,
    ) -> Handle<Expression> {
        let old = self.add(Expression::Load { pointer });
        let condition = self.add(Expression::Binary {
            op: BinaryOperator::Equal,
            left: this,
            right: which,
        });
        self.add(Expression::Select {
            condition,
            accept: new,
            reject: old,
        })
    }

    fn add(&mut self, expression: Expression) -> Handle<Expression> {
        let is_there = expression.needs_pre_emit();
        let at = self.expressions.append(expression, Span::UNDEFINED);
        if !is_there {
            let emit = Statement::Emit(Range::new_from_bounds(at, at));
            self.block.push(emit, Span::UNDEFINED);
        }
        at
    }
}

fn number(index: u32) -> Expression {
    Expression::Literal(Literal::U32(index))
}

#[cfg(test)]
mod tests {
    use crate::testing::device;
    use std::fmt::Write;

    /// What Windows' compiler says about writes into a list that a structure holds.
    /// Whatever it takes needs no copy.
    #[test]
    fn a_compiler_takes_a_held_list_in_a_list() {
        let (device, _) = device();
        let mut said = String::new();
        for body in [
            "var all: Kept; all.list[i] = x; return all.list[1];",
            "var all: Kept; all.list[1] = x; return all.list[i];",
            "var all: array<Kept, 1>; all[0].list[i] = x; return all[0].list[1];",
            "var all: array<Kept, 2>; all[0].list[i] = x; return all[0].list[1];",
            "var all: array<Kept, 2>; all[1].list[i] = x; return all[1].list[1];",
            "var all: array<Kept, 2>; all[i].list[i] = x; return all[1].list[1];",
            "var all: array<Kept, 1>; all[min(u32(i), 0u)].list[i] = x; return all[0].list[1];",
            "own[0].list[i] = x; return own[0].list[1];",
            "var all: array<Kept, 1>; fill(&all, i, x); return all[0].list[1];",
            "var both: array<Both, 1>; both[0].kept.list[i] = x; return both[0].kept.list[1];",
            "var all: array<Kept, 1>; all[0].turns[i][1] = vec2f(x); return all[0].turns[1][1].y;",
            "var all: array<Kept, 1>; all[0].turns[i] = mat2x2f(x, x, x, x); return all[0].turns[1][1].y;",
            "var rows: array<Rows, 1>; rows[0].rows[i][i] = x; return rows[0].rows[1][1];",
            "var all: array<Kept, 1>; for (var k = 0; k <= i; k++) { all[0].list[k] = x; } return all[0].list[1];",
            "var all: array<Kept, 1>; for (var k = 0; k < 2; k++) { all[0].list[k] = x; } return all[0].list[i];",
            "var all: array<Kept, 1>; all[0] = own[0]; all[0].list[i] = x; let one = all[0]; return one.list[1];",
            "var long: array<Long, 1>; for (var k = 0; k < 192; k++) { long[0].list[k].x = f32(k) * x; } return long[0].list[143 + i].x;",
        ] {
            let text = format!(
                "struct Kept {{ ink: vec4f, turn: mat3x2f, turns: array<mat2x2f, 2>, list: array<f32, 3> }}
                 struct Both {{ much: f32, kept: Kept }}
                 struct Rows {{ much: f32, rows: array<array<f32, 3>, 2> }}
                 struct Long {{ much: f32, list: array<vec4f, 192> }}
                 var<private> own: array<Kept, 1>;
                 fn fill(all: ptr<function, array<Kept, 1>>, i: i32, x: f32) {{ (*all)[0].list[i] = x; }}
                 fn shown(i: i32, x: f32) -> f32 {{ {body} }}
                 @group(0) @binding(0) var<storage, read_write> given: array<f32>;
                 @compute @workgroup_size(1)
                 fn all_of_them() {{ given[2] = shown(i32(given[0]), given[1]); }}"
            );
            let [own, foreign] = [wgpu::ErrorFilter::Validation, wgpu::ErrorFilter::Internal]
                .map(|kind| device.push_error_scope(kind));
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: None,
                source: wgpu::ShaderSource::Wgsl(text.into()),
            });
            let _ = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: None,
                layout: None,
                module: &module,
                entry_point: None,
                compilation_options: Default::default(),
                cache: None,
            });
            let foreign = pollster::block_on(foreign.pop());
            let own = pollster::block_on(own.pop());
            let words = foreign.or(own).map(|error| format!("{error:?}"));
            let _ = match words {
                None => writeln!(said, "TAKEN    {body}"),
                Some(words) => writeln!(said, "REFUSED  {body}\n         {words}"),
            };
        }
        println!("{said}");
    }
}
