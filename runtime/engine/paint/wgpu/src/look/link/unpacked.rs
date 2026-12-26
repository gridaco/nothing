//! Lets no unpacked number go below minus one, for Windows.
//!
//! As a byte with a sign -127 stands for minus one, and so does -128. What the
//! library writes for Direct3D divides both by 127, and goes too far.
//! `functions_give_what_they_give_on_a_card` tells whether it has to be limited.
use super::moves::{self, Moved};
use std::mem::take;
use wgpu::naga::{Expression, Function, Literal, MathFunction, Module, Span, VectorSize};

/// Let every function of a module limit them.
pub(super) fn limit(module: &mut Module) {
    for (_, function) in module.functions.iter_mut() {
        if (function.expressions.iter()).any(|(_, expression)| size(expression).is_some()) {
            limit_in(function);
        }
    }
}

fn limit_in(function: &mut Function) {
    let mut old = take(&mut function.expressions);
    let expressions = &mut function.expressions;
    let least = Expression::Literal(Literal::F32(-1.));
    let least = expressions.append(least, Span::UNDEFINED);
    let mut now = Vec::with_capacity(old.len());
    for (_, mut expression, span) in old.drain() {
        moves::in_expression(&mut expression, &now);
        let size = size(&expression);
        let first = expressions.append(expression, span);
        let last = size.map(|size| {
            let value = least;
            let least = expressions.append(Expression::Splat { size, value }, span);
            let limited = Expression::Math {
                fun: MathFunction::Max,
                arg: first,
                arg1: Some(least),
                arg2: None,
                arg3: None,
            };
            expressions.append(limited, span)
        });
        now.push(Moved {
            first,
            last: last.unwrap_or(first),
        });
    }
    moves::in_function(function, &now);
}

/// How many numbers this unpacks that have a sign.
fn size(expression: &Expression) -> Option<VectorSize> {
    let Expression::Math { fun, .. } = expression else {
        return None;
    };
    match fun {
        MathFunction::Unpack2x16snorm => Some(VectorSize::Bi),
        MathFunction::Unpack4x8snorm => Some(VectorSize::Quad),
        _ => None,
    }
}
