//! Keeps a spare number in each of an author's variables with a list.
//!
//! Metal's compiler goes wrong with a variable that is one list and nothing
//! else, and never says so. A long row that is copied into the last part of it
//! comes out as zeros. Numbers that are stored under a condition can be there
//! without it, or not be there with it. A few lines of plain Metal show both.
//! With one more number in the variable, neither happens. That is so on macOS 26
//! with an M4 Pro. On another system `a_copied_list_keeps_its_numbers` tells.
//!
//! It is for Metal alone. Elsewhere only a whole variable can be handed to a
//! function, and with a spare number the list is a part of one.
use super::super::blocks_mut;
use wgpu::naga::{
    Block, Expression, Function, GlobalVariable, Handle, Literal, Module, Range, Scalar, Span,
    Statement, StructMember, Type, TypeInner, UniqueArena,
    proc::{Alignment, Layouter},
};

/// Give one to every variable of a module that has only an author's functions.
pub(super) fn keep(module: &mut Module) {
    let mut layouts = Layouter::default();
    let measured = layouts.update(module.to_ctx());
    measured.expect("the reader has let these types through");
    let number = Type {
        name: None,
        inner: TypeInner::Scalar(Scalar::F32),
    };
    let number = module.types.insert(number, Span::UNDEFINED);
    let spare = Spare { layouts, number };
    let expressions = &mut module.global_expressions;
    let variables = module.global_variables.iter_mut().map(|(_, variable)| {
        let GlobalVariable { ty, init, .. } = variable;
        let has_one = spare.keep(ty, &mut module.types);
        if let (true, Some(init)) = (has_one, init) {
            let mut add = |expression| expressions.append(expression, Span::UNDEFINED);
            let components = vec![*init, add(ZERO)];
            *init = add(Expression::Compose {
                ty: *ty,
                components,
            });
        }
        has_one
    });
    let outside: Vec<_> = variables.collect();
    for (_, function) in module.functions.iter_mut() {
        spare.keep_in(function, &outside, &mut module.types);
    }
}

const ZERO: Expression = Expression::Literal(Literal::F32(0.));

struct Spare {
    layouts: Layouter,
    number: Handle<Type>,
}

impl Spare {
    /// Put a number behind a variable of this type, if it is a list.
    fn keep(&self, variable: &mut Handle<Type>, types: &mut UniqueArena<Type>) -> bool {
        let ty = *variable;
        let (TypeInner::Array { .. } | TypeInner::Struct { .. }) = types[ty].inner else {
            return false;
        };
        let list = self.layouts[ty];
        let part = |ty, offset| StructMember {
            name: None,
            ty,
            binding: None,
            offset,
        };
        let end = Alignment::FOUR.round_up(list.size);
        let inner = TypeInner::Struct {
            members: vec![part(ty, 0), part(self.number, end)],
            span: list.alignment.max(Alignment::FOUR).round_up(end + 4),
        };
        *variable = types.insert(Type { name: None, inner }, Span::UNDEFINED);
        true
    }

    /// Give one to a function's variables. Whatever named a variable names the
    /// list in it from now on.
    fn keep_in(&self, function: &mut Function, outside: &[bool], types: &mut UniqueArena<Type>) {
        let variables = function.local_variables.iter_mut();
        let inside = variables.map(|(_, variable)| self.keep(&mut variable.ty, types));
        let inside: Vec<_> = inside.collect();
        let expressions = &mut function.expressions;
        let mut begin = Block::new();
        // Where each expression is now.
        let mut now = Vec::with_capacity(expressions.len());
        for (_, mut expression, span) in std::mem::take(expressions).drain() {
            move_parts(&mut expression, &now);
            let has_one = match expression {
                Expression::LocalVariable(variable) => inside[variable.index()],
                Expression::GlobalVariable(variable) => outside[variable.index()],
                _ => false,
            };
            let mut at = expressions.append(expression, span);
            if has_one {
                at = expressions.append(Expression::AccessIndex { base: at, index: 0 }, span);
                begin.push(Statement::Emit(Range::new_from_bounds(at, at)), span);
            }
            now.push(at);
        }
        for ((_, variable), has_one) in function.local_variables.iter_mut().zip(inside) {
            let Some(init) = &mut variable.init else {
                continue;
            };
            *init = now[init.index()];
            if has_one {
                let mut add = |expression| expressions.append(expression, Span::UNDEFINED);
                let components = vec![*init, add(ZERO)];
                let ty = variable.ty;
                *init = add(Expression::Compose { ty, components });
            }
        }
        let names = std::mem::take(&mut function.named_expressions).into_iter();
        function.named_expressions = names.map(|(at, name)| (now[at.index()], name)).collect();
        move_all(&mut function.body, &now);
        begin.append(&mut function.body);
        function.body = begin;
    }
}

/// Let an expression name its parts where they are now.
fn move_parts(expression: &mut Expression, now: &[Handle<Expression>]) {
    let to = |part: &mut Handle<Expression>| *part = now[part.index()];
    match expression {
        Expression::AccessIndex { base: part, .. }
        | Expression::Splat { value: part, .. }
        | Expression::Swizzle { vector: part, .. }
        | Expression::Load { pointer: part }
        | Expression::Unary { expr: part, .. }
        | Expression::Relational { argument: part, .. }
        | Expression::As { expr: part, .. }
        | Expression::Bitcast { expr: part, .. } => to(part),
        Expression::Access { base, index } => [base, index].into_iter().for_each(to),
        Expression::Binary { left, right, .. } => [left, right].into_iter().for_each(to),
        Expression::Select {
            condition,
            accept,
            reject,
        } => [condition, accept, reject].into_iter().for_each(to),
        Expression::Math {
            arg,
            arg1,
            arg2,
            arg3,
            ..
        } => {
            to(arg);
            [arg1, arg2, arg3].into_iter().flatten().for_each(to);
        }
        Expression::Compose { components, .. } => components.iter_mut().for_each(to),
        // An author's function has no other expression with parts.
        _ => {}
    }
}

/// The same for all that a block does.
fn move_all(block: &mut Block, now: &[Handle<Expression>]) {
    let to = |value: &mut Handle<Expression>| *value = now[value.index()];
    for statement in block.iter_mut() {
        match statement {
            Statement::Emit(range) => {
                if let Some((first, last)) = range.first_and_last() {
                    *range = Range::new_from_bounds(now[first.index()], now[last.index()]);
                }
            }
            Statement::If {
                condition: value, ..
            }
            | Statement::Switch {
                selector: value, ..
            } => to(value),
            Statement::Loop { break_if, .. } => break_if.iter_mut().for_each(to),
            Statement::Return { value } => value.iter_mut().for_each(to),
            Statement::Store { pointer, value } => [pointer, value].into_iter().for_each(to),
            Statement::Call {
                arguments, result, ..
            } => arguments.iter_mut().chain(result).for_each(to),
            _ => {}
        }
        for block in blocks_mut(statement) {
            move_all(block, now);
        }
    }
}
