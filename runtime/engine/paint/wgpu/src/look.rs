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
mod unfinished;
mod words;
mod work;

pub use given_up::give_up;
pub use limits::LONGEST;
pub use read::{Control, Kind, Program};
pub(crate) use ready::Looks;
pub(crate) use unfinished::{Answer, Watched};
pub(crate) use work::{Looked, looked};

use wgpu::naga::{Block, Span, Statement};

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
