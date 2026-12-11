mod background;
mod context;
mod diagnostics;
mod files;
mod long;
mod memory;
mod monitor;
mod review;
mod rules;
#[cfg(test)]
mod testing;
mod todo;
mod touches;
mod untrusted;
mod verify;
mod worktree;

use crate::tools::lsp::Servers;
use crate::tools::lsp::bundle::{Bundle, Touched};
use background::Background;
use context::Context;
use diagnostics::Diagnostics;
use files::Changed;
use long::Long;
use memory::Memories;
pub use monitor::Monitor;
use review::Review;
use rules::Rules;
use sdk::{Platform, Reminder};
use std::sync::{Mutex, MutexGuard, PoisonError};
use todo::Todo;
use touches::Touches;
use untrusted::Untrusted;
use verify::Verify;
use worktree::Worktree;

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
        Box::new(Memories::default()),
        Box::new(Verify::default()),
        Box::new(Review::default()),
        Box::new(Untrusted),
        Box::new(Worktree::default()),
    ]
}

pub fn diagnostics(servers: &Servers, bundled: bool) -> Option<Box<dyn Reminder>> {
    let reminder = Diagnostics {
        servers: servers.clone(),
    };
    (servers.configured() || bundled).then(|| Box::new(reminder) as Box<dyn Reminder>)
}

pub fn touches(touched: &Touched, bundles: &[Bundle]) -> Option<Box<dyn Reminder>> {
    let reminder = Touches {
        touched: touched.clone(),
        bundles: bundles.to_vec(),
    };
    (!bundles.is_empty()).then(|| Box::new(reminder) as Box<dyn Reminder>)
}

fn held<T>(state: &Mutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}
