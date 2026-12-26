//! Takes lists of matrices with two rows out of structures, for Windows.
//!
//! Direct3D places such a matrix differently in a structure. So the library
//! writes it as its columns there, and turns a list of them back into matrices
//! where a function loads it from a variable. If the structure is only a value,
//! like an input of a function, it forgets that, and Windows refuses the shader.
//! So here each of those structures goes through a variable.
//! `a_card_takes_small_matrices` tells whether it has to.
use super::{super::blocks_mut, moves};
use std::collections::HashMap;
use wgpu::naga::{
    Block, Expression, Function, Handle, LocalVariable, Module, Range, Span, Statement, Type,
    TypeInner, UniqueArena, VectorSize,
    valid::{FunctionInfo, ModuleInfo},
};

/// Let every function load them from a variable.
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
        load_in(function, &info[handle], (types, &lists));
    }
}

fn load_in(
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
    let mut old = std::mem::take(&mut function.expressions);
    let expressions = &mut function.expressions;
    let mut begin = Block::new();
    // A variable for each, and the list in it.
    let mut places = HashMap::new();
    for (at, expression) in old.iter() {
        let Some((ty, index)) = out_of(expression) else {
            continue;
        };
        let variable = LocalVariable {
            name: None,
            ty,
            init: None,
        };
        let variable = function.local_variables.append(variable, Span::UNDEFINED);
        let mut add = |expression| expressions.append(expression, Span::UNDEFINED);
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
        moves::in_expression(&mut expression, &now);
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
