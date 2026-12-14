mod checkouts;
mod exceptions;
mod failures;
mod foreground;
mod frozen;
mod guard;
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
use guard::Guard;
use hooks::Hooks;
use repeat::{Cycle, Loop, Retry};
use sdk::ports::Files;
use sdk::{Guardrail, Hook};
use secrets::Secrets;
use sensitive::Sensitive;
use std::sync::Arc;
use workspace::Workspace;
use worktrees::Worktrees;

pub use checkouts::checkouts;
pub use secrets::protected;
pub use worktrees::{
    IGNORED, SWITCH as WORKTREE_GUARDRAIL, keep_out_of_git, switched_on as worktree_guardrail,
    worktrees,
};

pub use guard::BEFORE;

pub struct Guards {
    pub hooks: Vec<Box<dyn Hook>>,
    pub widening: Box<dyn Guardrail>,
}

struct Widening {
    workspace: Arc<Workspace>,
    worktrees: Arc<Worktrees>,
}

impl Guardrail for Widening {
    fn name(&self) -> &'static str {
        "widening"
    }

    fn check(&self, _attempt: &sdk::Attempt, _past: &[sdk::Past]) -> Result<(), String> {
        Ok(())
    }

    fn configure(&self, config: &json::Value) {
        self.worktrees.configure(config);
    }

    fn widen(&self, folder: &str, files: &dyn Files) {
        self.workspace.widen(folder, files);
        self.worktrees.widen(folder, files);
    }
}

pub fn all(checkouts: Vec<String>, config: &json::Value, home: &str) -> Guards {
    let workspace = Arc::new(Workspace::new(home));
    let worktrees = Arc::new(Worktrees::new(checkouts, config, home));
    let secrets = Arc::new(Secrets {
        home: home.to_string(),
    });
    let hooks = vec![
        Guard::checking("workspace", Arc::clone(&workspace), Workspace::check),
        Guard::checking("secrets", secrets, Secrets::check),
        Guard::asking("sensitive", Arc::new(Sensitive), Sensitive::confirm),
        Guard::checking("foreground", Arc::new(Foreground), Foreground::check),
        Guard::checking("hooks", Arc::new(Hooks), Hooks::check),
        Guard::checking("failures", Arc::new(Failures { limit: 5 }), Failures::check),
        Guard::checking("retry", Arc::new(Retry), Retry::check),
        Guard::checking("loop", Arc::new(Loop { limit: 3 }), Loop::check),
        Guard::checking("cycle", Arc::new(Cycle), Cycle::check),
        Guard::checking("frozen", Arc::new(Frozen), Frozen::check),
        Guard::checking("worktree", Arc::clone(&worktrees), Worktrees::check),
    ];
    let widening = Box::new(Widening {
        workspace,
        worktrees,
    });
    Guards { hooks, widening }
}

#[cfg(test)]
mod tests;
