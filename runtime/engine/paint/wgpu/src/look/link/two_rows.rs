//! Reads matrices with two rows out of structures and lists, for Windows.
//!
//! Direct3D places such a matrix differently there. So the library writes it as
//! its columns, and goes wrong with them in two ways:
//!
//! - It turns a list of them back into matrices where a function loads it from a
//!   variable. If the structure around it is only a value, like an input of a
//!   function, it forgets that, and Windows refuses the shader. So here each of
//!   those structures goes through a variable.
//! - A column past the end is zero, not the last one. So the index is limited
//!   here.
//!
//! `a_card_takes_small_matrices` tells whether that has to be.
use super::{
    super::blocks_mut,
    moves::{self, Moved},
};
use std::collections::HashMap;
use wgpu::naga::{
    Block, Expression, Function, Handle, Literal, LocalVariable, MathFunction, Module, Range,
    Scalar, Span, Statement, Type, TypeInner, UniqueArena, VectorSize,
    valid::{FunctionInfo, ModuleInfo},
};

/// Let every function read them like that.
pub(super) fn load(module: &mut Module, info: &ModuleInfo) {
    let types = &module.types;
    let is_small = |ty: Handle<Type>| match types[ty].inner {
        TypeInner::Matrix { rows, .. } => rows == VectorSize::Bi,
        _ => false,
    };
    // Which types are such a list, or one of such lists.
    let mut lists: Vec<bool> = Vec::with_capacity(types.len());
    for (_, ty) in types.iter() {
        lists.push(match ty.inner {
            TypeInner::Array { base, .. } => is_small(base) || lists[base.index()],
            _ => false,
        });
    }
    for (handle, function) in module.functions.iter_mut() {
        read_in(function, &info[handle], (types, &lists));
    }
}

fn read_in(
    function: &mut Function,
    info: &FunctionInfo,
    (types, lists): (&UniqueArena<Type>, &[bool]),
) {
    // The structure that such a list comes out of, if that is a value, and which
    // of its parts the list is.
    let out_of = |expression: &Expression| {
        let Expression::AccessIndex { base, index } = expression else {
            return None;
        };
        let ty = info[*base].ty.handle()?;
        let TypeInner::Struct { members, .. } = &types[ty].inner else {
            return None;
        };
        lists[members[*index as usize].ty.index()].then_some((ty, *index))
    };
    // The last column, if this leads to one of a small matrix by index.
    let last_of = |expression: &Expression| {
        let Expression::Access { base, .. } = expression else {
            return None;
        };
        let matrix = info[*base].ty.inner_with(types).pointer_base_type()?;
        match *matrix.inner_with(types) {
            TypeInner::Matrix {
                columns,
                rows: VectorSize::Bi,
                ..
            } => Some(columns as u32 - 1),
            _ => None,
        }
    };
    let mut old = std::mem::take(&mut function.expressions);
    let expressions = &mut function.expressions;
    let mut begin = Block::new();
    // One variable for all structures of a type, and the list in it.
    let mut variables = HashMap::new();
    let mut places = HashMap::new();
    // The numbers of the last columns.
    let mut lasts = HashMap::new();
    for (at, expression) in old.iter() {
        let mut add = |expression| expressions.append(expression, Span::UNDEFINED);
        if let Some(last) = last_of(expression) {
            let number = Expression::Literal(Literal::U32(last));
            lasts.entry(last).or_insert_with(|| add(number));
        }
        let Some((ty, index)) = out_of(expression) else {
            continue;
        };
        let variable = *variables.entry(ty).or_insert_with(|| {
            let variable = LocalVariable {
                name: None,
                ty,
                init: None,
            };
            function.local_variables.append(variable, Span::UNDEFINED)
        });
        let base = add(Expression::LocalVariable(variable));
        let list = add(Expression::AccessIndex { base, index });
        let emit = Statement::Emit(Range::new_from_bounds(list, list));
        begin.push(emit, Span::UNDEFINED);
        places.insert(at, (base, list));
    }
    // Where each expression is now, and what has to be stored before some.
    let mut now = Vec::with_capacity(old.len());
    let mut stores = HashMap::new();
    for (at, mut expression, span) in old.drain() {
        let last = last_of(&expression).map(|last| lasts[&last]);
        moves::in_expression(&mut expression, &now);
        if let (Some(last), Expression::Access { index, .. }) = (last, &mut expression) {
            let whole = Expression::As {
                expr: *index,
                target: Scalar::U32,
            };
            let first = expressions.append(whole, span);
            *index = expressions.append(least(first, last), span);
            let last = expressions.append(expression, span);
            now.push(Moved { first, last });
            continue;
        }
        let place = places.get(&at);
        let mut store = None;
        if let (Some(&(pointer, list)), Expression::AccessIndex { base, .. }) = (place, &expression)
        {
            let value = *base;
            store = Some(Statement::Store { pointer, value });
            expression = Expression::Load { pointer: list };
        }
        let at = expressions.append(expression, span);
        stores.extend(store.map(|store| (at, store)));
        now.push(at.into());
    }
    moves::in_function(function, &now);
    store_before(&mut function.body, &stores);
    begin.append(&mut function.body);
    function.body = begin;
}

/// The smaller one of two numbers.
fn least(one: Handle<Expression>, other: Handle<Expression>) -> Expression {
    Expression::Math {
        fun: MathFunction::Min,
        arg: one,
        arg1: Some(other),
        arg2: None,
        arg3: None,
    }
}

/// Let a block do these right before it works out what they are for.
fn store_before(block: &mut Block, stores: &HashMap<Handle<Expression>, Statement>) {
    let mut all = Block::with_capacity(block.len());
    for (mut statement, span) in std::mem::take(block).span_into_iter() {
        for block in blocks_mut(&mut statement) {
            store_before(block, stores);
        }
        match &statement {
            Statement::Emit(range) if range.clone().any(|it| stores.contains_key(&it)) => {
                for it in range.clone() {
                    if let Some(store) = stores.get(&it) {
                        all.push(store.clone(), span);
                    }
                    all.push(Statement::Emit(Range::new_from_bounds(it, it)), span);
                }
            }
            _ => all.push(statement, span),
        }
    }
    *block = all;
}
