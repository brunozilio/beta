mod checkouts;
pub(crate) mod commands;
mod exceptions;
mod failures;
mod foreground;
mod gitdir;
mod guard;
mod hooks;
mod landing;
mod linked;
mod moves;
pub(crate) mod operands;
pub(crate) mod plain;
mod publishing;
mod repeat;
mod scratch;
pub(crate) mod secrets;
pub(crate) mod sensitive;
mod spelled;
mod store;
#[cfg(test)]
mod testing;
pub mod touched;
mod workspace;
mod worktrees;
mod writes;

use failures::Failures;
use foreground::Foreground;
use gitdir::GitFolders;
use guard::Guard;
use hooks::Hooks;
use linked::Linked;
use publishing::Publishing;
use repeat::{Cycle, Loop, Retry};
use scratch::Scratch;
use sdk::Attempt;
use sdk::hook::{Event, Hook, HookCtx, HookResult};
use sdk::ports::Files;
use secrets::Secrets;
use sensitive::Sensitive;
use std::sync::Arc;
use store::Store;
use workspace::Workspace;
use worktrees::Worktrees;

pub use checkouts::checkouts;
pub(crate) use landing::landing;
pub(crate) use moves::pieces;
pub(crate) use scratch::INSIDE;
pub use secrets::globbed::alike;
pub use secrets::lexer::LOOSE;
pub use secrets::protected;
pub use workspace::resolve;
pub(crate) use workspace::scratch;
pub use worktrees::{
    IGNORED, SWITCH as WORKTREE_GUARDRAIL, keep_out_of_git, switched_on as worktree_guardrail,
    worktrees,
};
pub use writes::writes;

pub use guard::BEFORE;

pub struct Guards {
    pub hooks: Vec<Box<dyn Hook>>,
}

struct Widening {
    workspace: Arc<Workspace>,
    worktrees: Arc<Worktrees>,
}

impl Hook for Widening {
    fn name(&self) -> &str {
        "widening"
    }

    fn event(&self) -> &str {
        "FolderAdded"
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        if let Event::FolderAdded { folder } = event {
            self.workspace.widen(folder, ctx.tools.files);
            self.worktrees.widen(folder, ctx.tools.files);
        }
        Ok(HookResult::default())
    }
}

struct Configured(Arc<Worktrees>);

impl Hook for Configured {
    fn name(&self) -> &str {
        "worktree_settings"
    }

    fn event(&self) -> &str {
        "SettingsSaved"
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        if let Event::SettingsSaved { config, .. } = event {
            self.0.configure(config);
        }
        Ok(HookResult::default())
    }
}

pub fn sandboxed() -> Box<dyn Hook> {
    Guard::checking("sandbox", Arc::new(Scratch), Scratch::check)
}

pub fn publishing(reviewed: String) -> Box<dyn Hook> {
    let state = Arc::new(Publishing::new(reviewed));
    Guard::asking("review", state, Publishing::confirm)
}

pub fn store(home: &str, user: &str, inside: bool) -> Box<dyn Hook> {
    let store = Store::new(home, user).inside(inside);
    Guard::checking("store", Arc::new(store), Store::check)
}

pub fn kept_from(
    (home, user): (&str, &str),
    files: &dyn Files,
    (root, path): (&str, &str),
) -> Result<(), String> {
    let attempt = Attempt {
        tool: "Write",
        args: &json::Value::Null,
        read_only: false,
        edits: true,
        paths: &[path.to_string()],
        root,
        files,
        skill: None,
    };
    Store::new(home, user).check(&attempt, &[])
}

pub fn all(checkouts: Vec<String>, config: &json::Value, home: &str, store: &str) -> Guards {
    held(checkouts, config, (home, store), false)
}

pub fn held(
    checkouts: Vec<String>,
    config: &json::Value,
    (home, store): (&str, &str),
    inside: bool,
) -> Guards {
    let workspace = Arc::new(Workspace::new(home).inside(inside));
    let worktrees = Arc::new(Worktrees::new(checkouts, config, home));
    let secrets = Arc::new(Secrets {
        home: home.to_string(),
        store: store.to_string(),
    });
    let links = Linked {
        home: home.trim_end_matches('/').to_string(),
    };
    let hooks: Vec<Box<dyn Hook>> = vec![
        Box::new(Configured(Arc::clone(&worktrees))),
        Box::new(Widening {
            workspace: Arc::clone(&workspace),
            worktrees: Arc::clone(&worktrees),
        }),
        Guard::checking("workspace", Arc::clone(&workspace), Workspace::check),
        Guard::checking("secrets", secrets, Secrets::check),
        Guard::checking("links", Arc::new(links), Linked::check),
        Guard::asking("sensitive", Arc::new(Sensitive), Sensitive::confirm),
        Guard::checking("foreground", Arc::new(Foreground), Foreground::check),
        Guard::checking("hooks", Arc::new(Hooks), Hooks::check),
        Guard::checking("failures", Arc::new(Failures { limit: 5 }), Failures::check),
        Guard::checking("retry", Arc::new(Retry), Retry::check),
        Guard::checking("loop", Arc::new(Loop { limit: 3 }), Loop::check),
        Guard::checking("cycle", Arc::new(Cycle), Cycle::check),
        Guard::asking("git", Arc::new(GitFolders::new(home)), GitFolders::confirm),
        Guard::asking("configuration", Arc::clone(&worktrees), Worktrees::confirm),
        Guard::checking("worktree", worktrees, Worktrees::check),
    ];
    Guards { hooks }
}

#[cfg(test)]
mod tests;
