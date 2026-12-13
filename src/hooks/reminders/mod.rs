mod background;
mod context;
mod diagnostics;
mod discovery;
mod files;
mod long;
mod memory;
mod meter;
mod monitor;
mod pull_request;
mod pushed;
mod rules;
mod shell;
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
use discovery::Discovery;
use files::Changed;
use long::Long;
use memory::Memories;
use meter::Meter;
pub use monitor::Monitor;
use pull_request::PullRequest;
use pushed::Pushed;
use rules::Rules;
use sdk::{Platform, Reminder};
use shell::Shell;
use std::sync::{Mutex, MutexGuard, PoisonError};
use todo::Todo;
use touches::Touches;
use untrusted::Untrusted;
use verify::Verify;
use worktree::Worktree;

pub fn all(platform: &Platform, checkouts: Vec<String>) -> Vec<Box<dyn Reminder>> {
    vec![
        Box::new(Background::default()),
        Box::new(Context {
            os: platform.os.clone(),
            arch: platform.arch.clone(),
        }),
        Box::new(Discovery),
        Box::new(Changed::default()),
        Box::new(Long::default()),
        Box::new(Todo::default()),
        Box::new(Rules::default()),
        Box::new(Memories::default()),
        Box::new(Verify::default()),
        Box::new(Shell::default()),
        Box::new(Untrusted),
        Box::new(PullRequest),
        Box::new(Pushed::default()),
        Box::new(Worktree::new(checkouts)),
        Box::new(Meter::default()),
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

#[cfg(test)]
mod tests;
