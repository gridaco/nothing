//! Empties the functions that nobody calls.
//!
//! One of them can take something that nobody can give it here, such as a
//! texture. Without them, whoever changes functions for a card never meets that,
//! and the card's compiler has less to read.
use super::{contract::Found, statements};
use wgpu::naga::{Function, Handle, Module, Statement};

/// Leave only those of an author's functions that these call, and what those
/// call in turn.
pub(super) fn from(
    first: impl IntoIterator<Item = Handle<Function>>,
    ours: &Found,
    module: &mut Module,
) {
    let mut is_called = vec![false; module.functions.len()];
    for function in first {
        is_called[function.index()] = true;
    }
    // A function can only call those before it.
    for (handle, function) in module.functions.iter().rev() {
        if !is_called[handle.index()] {
            continue;
        }
        statements(&function.body, &mut |statement, _| {
            if let Statement::Call { function, .. } = statement {
                is_called[function.index()] = true;
            }
        });
    }
    for (handle, function) in module.functions.iter_mut() {
        if !is_called[handle.index()] && ours.which(handle).is_none() {
            let name = function.name.take();
            *function = Function {
                name,
                ..Function::default()
            };
        }
    }
}
