//! Shaders that authors write for a step in a list of effects.
//!
//! An author's file has a function that says which color belongs at a point. The
//! description of a scene links the file and gives the function its values.
mod ask;
mod called;
mod contract;
mod given_up;
mod limits;
mod link;
mod mistakes;
mod numbers;
mod read;
mod ready;
mod run;
mod stop;
mod tables;
mod types;
mod unfinished;
mod words;
mod work;

pub use contract::{Control, Kind};
pub use given_up::give_up;
pub use limits::LONGEST;
pub use read::Program;
pub(crate) use ready::Looks;
pub(crate) use unfinished::{Answer, Watched};
pub(crate) use work::{Input, Looked, looked};

use crate::sheet::ROOM;
use wgpu::naga::{Arena, Block, Constant, Expression, Function, Handle, Span, Statement};

/// So many pixels at most has the image on which a look finds what lies far away
/// from the picture. Whoever bounds what is painted can count on that.
pub const COARSE: u64 = ROOM;

/// Everything that a block does, also what stands in others inside of it.
fn statements(block: &Block, see: &mut impl FnMut(&Statement, Span)) {
    for (statement, &span) in block.span_iter() {
        see(statement, span);
        for block in blocks(statement) {
            statements(block, see);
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

/// Whether the library writes this out wherever something names it. A constant
/// is there once if it has a name of its own.
fn is_written_out(constants: &Arena<Constant>, expression: &Expression) -> bool {
    match expression {
        Expression::ZeroValue(_) => true,
        Expression::Constant(constant) => constants[*constant].name.is_none(),
        _ => false,
    }
}

/// The blocks that stand in a statement.
fn blocks(statement: &Statement) -> Vec<&Block> {
    match statement {
        Statement::Block(block) => vec![block],
        Statement::If { accept, reject, .. } => vec![accept, reject],
        Statement::Switch { cases, .. } => cases.iter().map(|case| &case.body).collect(),
        Statement::Loop {
            body, continuing, ..
        } => vec![body, continuing],
        _ => Vec::new(),
    }
}

/// The same for whoever changes something in them.
fn statements_mut(block: &mut Block, change: &mut impl FnMut(&mut Statement)) {
    for statement in block.iter_mut() {
        change(statement);
        for block in blocks_mut(statement) {
            statements_mut(block, change);
        }
    }
}

/// The blocks for whoever changes them.
fn blocks_mut(statement: &mut Statement) -> Vec<&mut Block> {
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
