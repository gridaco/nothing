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
use super::moves;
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
            moves::in_expression(&mut expression, &now);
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
            now.push(at.into());
        }
        moves::in_function(function, &now);
        for ((_, variable), has_one) in function.local_variables.iter_mut().zip(inside) {
            if let (true, Some(init)) = (has_one, &mut variable.init) {
                let expressions = &mut function.expressions;
                let mut add = |expression| expressions.append(expression, Span::UNDEFINED);
                let components = vec![*init, add(ZERO)];
                let ty = variable.ty;
                *init = add(Expression::Compose { ty, components });
            }
        }
        begin.append(&mut function.body);
        function.body = begin;
    }
}
