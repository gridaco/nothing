//! Shaders that authors write for a step in a list of effects.
//!
//! An author's file has a function that says which color belongs at a point. The
//! description of a scene links the file and gives the function its values.
mod ask;
mod given_up;
mod limits;
mod link;
mod read;
mod ready;
mod run;
mod stop;
mod tables;
mod unfinished;
mod words;
mod work;

pub use given_up::give_up;
pub use limits::LONGEST;
pub use read::{Control, Kind, Program};
pub(crate) use ready::Looks;
pub(crate) use unfinished::{Answer, Watched};
pub(crate) use work::{Looked, looked};

use wgpu::naga::{Block, Expression, Function, Handle, Span, Statement};

/// Everything that a block does, also what stands in others inside of it.
fn statements(block: &Block, see: &mut impl FnMut(&Statement, Span)) {
    for (statement, &span) in block.span_iter() {
        see(statement, span);
        match statement {
            Statement::Block(block) => statements(block, see),
            Statement::If { accept, reject, .. } => {
                statements(accept, see);
                statements(reject, see);
            }
            Statement::Switch { cases, .. } => {
                for case in cases {
                    statements(&case.body, see);
                }
            }
            Statement::Loop {
                body, continuing, ..
            } => {
                statements(body, see);
                statements(continuing, see);
            }
            _ => {}
        }
    }
}

/// Whether a function gets a value of its own from this. What stands inside of
/// another value is only looked up there, unless it has a name.
fn is_held(function: &Function, value: Handle<Expression>) -> bool {
    let is_part = matches!(
        function.expressions[value],
        Expression::Access { .. } | Expression::AccessIndex { .. }
    );
    !is_part || function.named_expressions.contains_key(&value)
}

/// The blocks that stand in a statement.
fn blocks(statement: &mut Statement) -> Vec<&mut Block> {
    match statement {
        Statement::Block(block) => vec![block],
        Statement::If { accept, reject, .. } => vec![accept, reject],
        Statement::Switch { cases, .. } => cases.iter_mut().map(|case| &mut case.body).collect(),
        Statement::Loop {
            body, continuing, ..
        } => vec![body, continuing],
        _ => Vec::new(),
    }
}
