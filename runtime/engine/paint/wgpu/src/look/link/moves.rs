//! Lets a function name its expressions where they stand now.
use super::super::blocks_mut;
use std::mem::take;
use wgpu::naga::{Block, Expression, Function, Handle, Range, Statement};

/// What one of them has become: the last of these, which needs the others.
#[derive(Clone, Copy)]
pub(super) struct Moved {
    pub(super) first: Handle<Expression>,
    pub(super) last: Handle<Expression>,
}

impl From<Handle<Expression>> for Moved {
    fn from(at: Handle<Expression>) -> Self {
        Self {
            first: at,
            last: at,
        }
    }
}

/// Let whatever names one of these name the first part of it from now on.
pub(super) fn into_first_part(function: &mut Function, those: impl Fn(&Expression) -> bool) {
    let expressions = &mut function.expressions;
    let mut begin = Block::new();
    let mut now = Vec::with_capacity(expressions.len());
    for (_, mut expression, span) in take(expressions).drain() {
        in_expression(&mut expression, &now);
        let is_one = those(&expression);
        let mut at = expressions.append(expression, span);
        if is_one {
            at = expressions.append(Expression::AccessIndex { base: at, index: 0 }, span);
            begin.push(Statement::Emit(Range::new_from_bounds(at, at)), span);
        }
        now.push(at.into());
    }
    in_function(function, &now);
    begin.append(&mut function.body);
    function.body = begin;
}

/// Do so for all that isn't an expression itself. `now` has each of them by its
/// old number.
pub(super) fn in_function(function: &mut Function, now: &[Moved]) {
    let to = |at: Handle<Expression>| now[at.index()].last;
    let variables = function.local_variables.iter_mut();
    let begin = variables.filter_map(|(_, variable)| variable.init.as_mut());
    begin.for_each(|value| *value = to(*value));
    let names = take(&mut function.named_expressions).into_iter();
    function.named_expressions = names.map(|(at, name)| (to(at), name)).collect();
    in_block(&mut function.body, now);
}

/// Let an expression name its parts where they are now.
pub(super) fn in_expression(expression: &mut Expression, now: &[Moved]) {
    let to = |part: &mut Handle<Expression>| *part = now[part.index()].last;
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
fn in_block(block: &mut Block, now: &[Moved]) {
    let to = |value: &mut Handle<Expression>| *value = now[value.index()].last;
    for statement in block.iter_mut() {
        match statement {
            Statement::Emit(range) => {
                if let Some((first, last)) = range.first_and_last() {
                    let (first, last) = (now[first.index()].first, now[last.index()].last);
                    *range = Range::new_from_bounds(first, last);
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
            in_block(block, now);
        }
    }
}
