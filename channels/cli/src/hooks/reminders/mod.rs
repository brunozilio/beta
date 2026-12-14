mod background;
mod context;
mod diagnostics;
mod discovery;
mod files;
mod hooked;
mod long;
mod memory;
mod meter;
mod monitor;
mod pull_request;
mod pushed;
mod rules;
mod shell;
mod switches;
#[cfg(test)]
pub(crate) mod testing;
mod todo;
mod touches;
mod untrusted;
mod verify;
mod worktree;

use crate::tools::lsp::Servers;
use crate::tools::lsp::bundle::{Bundle, Touched};
use background::Background;
use context::Context;
pub use diagnostics::Diagnostics;
use discovery::Discovery;
use files::Changed;
pub use hooked::{AFTER, Group, IDLE, PROMPT, Reminded, START, context, done, split, task, woken};
use long::Long;
use memory::Memories;
use meter::Meter;
pub use monitor::Monitor;
use pull_request::PullRequest;
use pushed::Pushed;
use rules::Rules;
use sdk::Platform;
use shell::Shell;
use std::sync::{Mutex, MutexGuard, PoisonError};
pub use switches::{NAMES, REMINDERS, reminded, reminder_problems, switched};
use todo::Todo;
use touches::Touches;
use untrusted::Untrusted;
use verify::Verify;
use worktree::Worktree;

pub fn all(platform: &Platform, checkouts: Vec<String>) -> Vec<Reminded> {
    vec![
        Background::default().reminded(),
        Context {
            os: platform.os.clone(),
            arch: platform.arch.clone(),
        }
        .reminded(),
        Discovery.reminded(),
        Changed::default().reminded(),
        Long::default().reminded(),
        Todo::default().reminded(),
        Rules::default().reminded(),
        Memories::default().reminded(),
        Verify::default().reminded(),
        Shell::default().reminded(),
        Untrusted.reminded(),
        PullRequest.reminded(),
        Pushed::default().reminded(),
        Worktree::new(checkouts).reminded(),
        Meter::default().reminded(),
    ]
}

pub fn diagnostics(servers: &Servers, bundled: bool) -> Option<Reminded> {
    let reminder = Diagnostics {
        servers: servers.clone(),
    };
    (servers.configured() || bundled).then(|| reminder.reminded())
}

pub fn touches(touched: &Touched, bundles: &[Bundle]) -> Option<Reminded> {
    let reminder = Touches {
        touched: touched.clone(),
        bundles: bundles.to_vec(),
    };
    (!bundles.is_empty()).then(|| reminder.reminded())
}

fn held<T>(state: &Mutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests;
