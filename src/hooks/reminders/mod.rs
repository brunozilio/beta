mod background;
mod context;
mod diagnostics;
mod files;
mod long;
mod monitor;
mod rules;
#[cfg(test)]
mod testing;
mod todo;
mod verify;

use crate::tools::lsp::Servers;
use background::Background;
use context::Context;
use diagnostics::Diagnostics;
use files::Changed;
use long::Long;
pub use monitor::Monitor;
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

pub fn diagnostics(servers: &Servers) -> Option<Box<dyn Reminder>> {
    let reminder = Diagnostics {
        servers: servers.clone(),
    };
    servers
        .configured()
        .then(|| Box::new(reminder) as Box<dyn Reminder>)
}

fn held<T>(state: &Mutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}
