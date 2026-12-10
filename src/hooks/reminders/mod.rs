mod background;
mod context;
mod files;
mod long;
mod rules;
#[cfg(test)]
mod testing;
mod todo;
mod verify;

use background::Background;
use context::Context;
use files::Changed;
use long::Long;
use rules::Rules;
use sdk::{Platform, Reminder};
use std::sync::{Mutex, MutexGuard, PoisonError};
use todo::Todo;
use verify::Verify;

pub fn all(platform: &Platform) -> Vec<Box<dyn Reminder>> {
    vec![
        Box::new(Background::default()),
        Box::new(Context {
            os: platform.os.clone(),
            arch: platform.arch.clone(),
        }),
        Box::new(Changed::default()),
        Box::new(Long::default()),
        Box::new(Todo::default()),
        Box::new(Rules::default()),
        Box::new(Verify::default()),
    ]
}

fn held<T>(state: &Mutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}
