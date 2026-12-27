//! Writes where an author writes one part of something by index, for Windows.
//!
//! In `color[i] = 1.0` only the shader itself knows which number is meant.
//! Windows' compiler can write into a list like that, and refuses a vector or a
//! matrix. So each of its parts is written here, with the new value or with the
//! one that it has. [`super::lists_of_one`] helps with a list in a structure.
//!
//! If a structure gets a whole matrix with two rows, what the library writes
//! for Direct3D changes only a copy of it. So its columns are written here, one
//! after the other.
//!
//! `a_card_writes_by_index` and `a_card_takes_small_matrices` tell whether that
//! comes out right.
use super::super::blocks_mut;
use std::mem::{replace, take};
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
            inside: &function.local_variables,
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
    inside: &'a Arena<LocalVariable>,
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
