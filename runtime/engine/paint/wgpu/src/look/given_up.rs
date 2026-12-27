//! Shaders of authors that don't run any more.
//!
//! A graphics card that gives up on a pass starts again, for every program on
//! the computer. Whoever shows a picture tries it a second time then, because
//! something else can be the reason. If the card gives up again, each picture
//! that comes next would cost everybody the same. So the shader is left alone
//! from then on, by all painters of this process, until its file has changed.
use crate::shader::Mistake;
use nothing_picture::{Shader, Shared};
use std::{
    collections::VecDeque,
    sync::{Mutex, MutexGuard, PoisonError},
};

/// So many are remembered. The one that was given up first may try again.
const MANY: usize = 64;

static GIVEN_UP: Mutex<VecDeque<Shared<Shader>>> = Mutex::new(VecDeque::new());

fn all() -> MutexGuard<'static, VecDeque<Shared<Shader>>> {
    GIVEN_UP.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Leave a shader alone from now on.
pub fn give_up(shader: Shared<Shader>) {
    let mut all = all();
    if !all.contains(&shader) {
        if all.len() == MANY {
            all.pop_front();
        }
        all.push_back(shader);
    }
}

/// Fail if a shader is left alone.
pub(super) fn check(shader: &Shared<Shader>) -> Result<(), Mistake> {
    if !all().contains(shader) {
        return Ok(());
    }
    let words = "the graphics card gave up twice while this ran. Either it takes too long, or \
                 another program does. It runs again once the file has changed or the program \
                 has started anew";
    Err(Mistake::new(&shader.file, words))
}
