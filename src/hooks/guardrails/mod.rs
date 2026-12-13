mod checkouts;
mod exceptions;
mod failures;
mod foreground;
mod frozen;
mod hooks;
pub(crate) mod plain;
mod repeat;
pub(crate) mod secrets;
pub(crate) mod sensitive;
#[cfg(test)]
mod testing;
mod workspace;
mod worktrees;
mod writes;

use failures::Failures;
use foreground::Foreground;
use frozen::Frozen;
use hooks::Hooks;
use repeat::{Cycle, Loop, Retry};
use sdk::Guardrail;
use secrets::Secrets;
use sensitive::Sensitive;
use workspace::Workspace;
use worktrees::Worktrees;

pub use checkouts::checkouts;
pub use secrets::protected;
pub use worktrees::{
    IGNORED, SWITCH as WORKTREE_GUARDRAIL, keep_out_of_git, switched_on as worktree_guardrail,
    worktrees,
};

pub fn all(checkouts: Vec<String>, config: &json::Value, home: &str) -> Vec<Box<dyn Guardrail>> {
    vec![
        Box::new(Workspace::new(home)),
        Box::new(Secrets {
            home: home.to_string(),
        }),
        Box::new(Sensitive),
        Box::new(Foreground),
        Box::new(Hooks),
        Box::new(Failures { limit: 5 }),
        Box::new(Retry),
        Box::new(Loop { limit: 3 }),
        Box::new(Cycle),
        Box::new(Frozen),
        Box::new(Worktrees::new(checkouts, config, home)),
    ]
}

#[cfg(test)]
mod tests;
