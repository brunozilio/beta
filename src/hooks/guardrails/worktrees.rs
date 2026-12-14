use super::checkouts::checkouts;
use super::exceptions::{self, Exception};
use super::plain::refusal;
use super::workspace::{expanded, resolve};
use json::Value;
use sdk::ports::Files;
use sdk::{Attempt, Past};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

pub const SWITCH: &str = "worktree_guardrail";
pub const IGNORED: &str = "/*\n!/.gitignore\n!/settings.json\n!/hooks\n!/skills\n!/agents\n";
const CONFIG: [&str; 5] = [
    "settings.json",
    "settings.local.json",
    "hooks",
    "skills",
    "agents",
];
pub struct Worktrees {
    checkouts: Mutex<Vec<String>>,
    home: String,
    team: Vec<Exception>,
    on: AtomicBool,
}

pub fn switched_on(kept: Option<&Value>) -> bool {
    !matches!(kept, Some(Value::Bool(false)))
}

fn enabled(config: &Value) -> bool {
    switched_on(config.get(SWITCH))
}

pub fn keep_out_of_git(files: &dyn Files, root: &str) {
    let root = root.trim_end_matches('/');
    let ignore = format!("{root}/{}/.gitignore", sys::brand::folder());
    let stale = files.read(&ignore).is_ok_and(|text| text.trim() == "*");
    if stale || !files.exists(&ignore) {
        let _ = files.write(&ignore, IGNORED);
    }
}

pub fn worktrees() -> String {
    format!("{}/worktrees", sys::brand::folder())
}

fn under(folder: &str, path: &str) -> bool {
    path.starts_with(&format!("{folder}/"))
}

impl Worktrees {
    pub fn new(checkouts: Vec<String>, config: &Value, home: &str) -> Worktrees {
        Worktrees {
            checkouts: Mutex::new(checkouts),
            home: home.trim_end_matches('/').to_string(),
            team: exceptions::team(config),
            on: AtomicBool::new(enabled(config)),
        }
    }

    fn checkouts(&self) -> Vec<String> {
        let held = self
            .checkouts
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        held.clone()
    }

    fn excepted(&self, path: &str) -> bool {
        self.team.iter().any(|each| each.covers(path))
    }

    fn held(&self, path: &str) -> bool {
        let home = sys::brand::folder();
        let own = |checkout: &String| under(&format!("{checkout}/{home}"), path);
        !self.checkouts().iter().any(own) && self.inside(path)
    }

    fn inside(&self, path: &str) -> bool {
        self.checkouts()
            .iter()
            .any(|checkout| path == checkout || under(checkout, path))
    }

    fn configures(&self, path: &str) -> bool {
        self.config(path, true)
    }

    fn config(&self, path: &str, around: bool) -> bool {
        let home = sys::brand::folder();
        self.checkouts().iter().any(|checkout| {
            CONFIG.iter().any(|name| {
                let kept = format!("{checkout}/{home}/{name}");
                path == kept || under(&kept, path) || (around && under(path, &kept))
            })
        }) && self.inside(path)
    }
}

impl Worktrees {
    pub(super) fn configure(&self, config: &Value) {
        self.on.store(enabled(config), Ordering::Relaxed);
    }

    pub(super) fn widen(&self, folder: &str, files: &dyn Files) {
        let mut held = self
            .checkouts
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let found = checkouts(files, folder);
        let new: Vec<String> = found
            .into_iter()
            .filter(|each| !held.contains(each))
            .collect();
        held.extend(new);
    }

    pub(super) fn check(&self, attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        if attempt.read_only {
            return Ok(());
        }
        let paths: Vec<String> = attempt
            .paths
            .iter()
            .map(|path| {
                expanded(&self.home, attempt.root, path)
                    .unwrap_or_else(|| resolve(attempt.root, path))
            })
            .collect();
        let folder = worktrees();
        if let Some(command) = attempt.args.get("command").and_then(Value::as_str) {
            let root = resolve(attempt.root, "");
            let place = paths.first().unwrap_or(&root);
            let on = self.on.load(Ordering::Relaxed);
            let held = (on && self.held(place)) || self.config(place, on);
            let Some(refused) = refusal(command).filter(|_| held) else {
                return Ok(());
            };
            return Err(format!(
                "{place} is a main checkout and {refused} is not one of its plain commands. Only plain commands run there: git that reads (status, log, diff, show, blame, grep, branch and tag listing, config --get and the like), git worktree, fetch, remote and submodule status or update --init --remote, gh that reads (gh api without a method, field, input or header; list, view, checks, diff and search), the read-only aws commands and plain reads (ls, cat, head, tail, wc, grep, rg, find, fd, tree, sort, cut, du, stat, diff, jq, sed -n <lines>p, which, echo, pwd, docker ps, images and inspect, xargs before one that cannot write and the like), joined by &&, ||, ; or |, with cd, < file and 2>&1 or a redirection to /dev/null; a write, a substitution, a variable, a subshell, another redirection or a word the shell would rewrite (braces, `~`, `$'...'`, a glob that could become an option) is refused; move into the task's worktree first (`cd {folder}/<task id>`), after creating it with `git worktree add {folder}/<task id> -b <task id>`"
            ));
        }
        if let Some(path) = paths.iter().find(|path| self.configures(path)) {
            return Err(format!(
                "{path} is the configuration of the harness in a main checkout (settings, hooks, skills, agents), which the agent never changes there; change it in a worktree ({folder}/<task id>) and through a pull request, or ask the person"
            ));
        }
        if !self.on.load(Ordering::Relaxed) {
            return Ok(());
        }
        match paths
            .iter()
            .find(|path| self.held(path) && !self.excepted(path))
        {
            None => Ok(()),
            Some(path) => Err(format!(
                "{path} is in a main checkout, which is never edited; run `git worktree add {folder}/<task id> -b <task id>` in the repository and edit the copy inside {folder}/<task id>, or ask the person to turn the worktree guardrail off in /config"
            )),
        }
    }
}

#[cfg(test)]
mod tests;
