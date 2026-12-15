mod seen;

use builtin::hooks::guardrails::touched::{self, Named};
use builtin::hooks::guardrails::{LOOSE, alike, resolve, worktrees};
use builtin::tools::reads_only;
use json::Value;
use sdk::Attempt;
use sdk::hook::{Event, Hook, HookCtx, HookResult};
use sdk::ports::Files;
use seen::{Found, Seen};
use std::sync::Arc;

const LIST: &str = ".frozen";

#[derive(Default)]
pub struct Frozen(Arc<Seen>);

pub struct Changed(Arc<Seen>);

pub fn hooks() -> Vec<Arc<dyn Hook>> {
    let seen = Arc::new(Seen::default());
    vec![Arc::new(Frozen(Arc::clone(&seen))), Arc::new(Changed(seen))]
}

struct Lock {
    root: String,
    list: String,
    paths: Vec<String>,
}

impl Lock {
    fn of(files: &dyn Files, path: &str) -> Option<Lock> {
        let marker = format!("/{}/", worktrees());
        let start = path.find(&marker)? + marker.len();
        let after = &path[start..];
        let name = after.split('/').next().unwrap_or(after);
        let id = name.strip_suffix(LIST).unwrap_or(name);
        let root = format!("{}{id}", &path[..start]);
        let list = format!("{root}{LIST}");
        let text = files.read(&list).ok()?;
        let paths = text
            .lines()
            .map(|line| line.trim().trim_start_matches("./").to_string())
            .filter(|line| !line.is_empty())
            .collect();
        Some(Lock { root, list, paths })
    }

    fn holds(&self, path: &str) -> bool {
        path == self.list
            || self.paths.iter().any(|held| {
                let full = format!("{}/{held}", self.root);
                path == full || (held.ends_with('/') && path.starts_with(&full))
            })
    }

    fn files(&self, files: &dyn Files, found: &mut Vec<String>) {
        found.push(self.list.clone());
        for held in &self.paths {
            let full = format!("{}/{}", self.root, held.trim_end_matches('/'));
            match held.ends_with('/') {
                true => seen::under(files, &full, found),
                false => found.push(full),
            }
        }
    }

    fn touched_by(&self, named: &Named) -> bool {
        let path = named.path.as_str();
        let known = path.split(LOOSE).next().unwrap_or_default();
        alike(path, &self.list)
            || self.paths.iter().any(|held| {
                let full = format!("{}/{}", self.root, held.trim_end_matches('/'));
                let under = held.ends_with('/') && known.starts_with(&format!("{full}/"));
                let above = || {
                    let cuts = full.match_indices('/').skip(1);
                    cuts.into_iter().any(|(at, _)| alike(path, &full[..at]))
                };
                alike(path, &full) || under || (named.sweeps && above())
            })
    }
}

fn mentioned(files: &dyn Files, command: &str, folder: &str) -> Vec<Lock> {
    let marker = format!("{}/", worktrees());
    let named = command
        .split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '=' | ';' | '&' | '|'))
        .filter(|word| word.contains(&marker))
        .map(|word| resolve(folder, word));
    std::iter::once(folder.to_string())
        .chain(named)
        .filter_map(|path| Lock::of(files, &path))
        .collect()
}

fn refused(path: &str) -> String {
    format!(
        "{path} is frozen: an acceptance test the QA approved, or the list that freezes them. The change must pass the test as it is. When the test and the spec contradict each other, stop and tell the person which criterion and which test; only a person changes a frozen test."
    )
}

fn commanded(locks: &[Lock], command: &str, folder: &str) -> Result<(), String> {
    let named = touched::named(command, folder);
    let touched = |lock: &&Lock| named.iter().any(|each| lock.touched_by(each));
    if let Some(lock) = locks.iter().find(touched) {
        return Err(refused(&lock.list));
    }
    match (locks.first(), touched::opaque(command)) {
        (Some(lock), Some(writer)) => Err(format!(
            "`{writer}` can rewrite files it does not name, and {} freezes acceptance tests the QA approved, so it is not run here. Change the files one by one with Edit, or stop and ask the person to run it; only a person changes a frozen test.",
            lock.list
        )),
        _ => Ok(()),
    }
}

fn mends(seen: &Seen, command: &str, folder: &str) -> bool {
    let words: Vec<&str> = command.split_whitespace().collect();
    let plain = |word: &&str| {
        let known = |c: char| c.is_ascii_alphanumeric() || "/._-^@".contains(c);
        word.chars().all(known)
    };
    let (base, rest) = match words.as_slice() {
        ["git", "-C", tree, rest @ ..] => (resolve(folder, tree), rest),
        ["git", rest @ ..] => (folder.to_string(), rest),
        _ => return false,
    };
    let paths = match rest {
        ["checkout" | "restore", "--", paths @ ..] | ["checkout", _, "--", paths @ ..] => paths,
        _ => return false,
    };
    let damaged = |path: &&str| seen.damaged(&resolve(&base, path));
    words.iter().all(plain) && !paths.is_empty() && paths.iter().all(damaged)
}

fn told(found: &Found) -> HookResult {
    let (changed, restored) = (found.changed.join(", "), found.restored.join(", "));
    let context = match (found.changed.is_empty(), found.restored.is_empty()) {
        (true, true) => return HookResult::default(),
        (true, false) => format!("Restored as frozen: {restored}. Go on."),
        (false, _) => format!(
            "STOP. After the command you just ran, what is frozen is no longer as it was: {changed}. These are acceptance tests the QA approved, or the list that freezes them, and only a person changes them. Before anything else, put each one back exactly as it was with `git checkout HEAD -- <path>` run in its worktree, the one change to a frozen file that is let through, and tell the person which command changed which file. If a file does not come back that way, stop the task and tell the person; never go on while a frozen test differs."
        ),
    };
    let show = (!found.changed.is_empty()).then(|| {
        format!(
            "A command changed frozen acceptance tests: {changed}. The agent was told to restore them and to tell you; check them with git before trusting a green run."
        )
    });
    HookResult {
        context: Some(context),
        show,
        ..HookResult::default()
    }
}

fn thread(ctx: &HookCtx) -> String {
    format!("{}/{}", ctx.session, ctx.thread)
}

impl Hook for Changed {
    fn name(&self) -> &str {
        "frozen_changed"
    }

    fn event(&self) -> &str {
        "PostToolUse"
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let Event::PostToolUse { .. } = event else {
            return Ok(HookResult::default());
        };
        Ok(told(&self.0.compare(ctx.tools.files, &thread(ctx))))
    }
}

impl Hook for Frozen {
    fn name(&self) -> &str {
        "frozen"
    }

    fn event(&self) -> &str {
        "PreToolUse"
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let Event::PreToolUse { attempt, .. } = event else {
            return Ok(HookResult::default());
        };
        Ok(match judged(&self.0, attempt, &thread(ctx)) {
            Ok(()) => HookResult::default(),
            Err(refused) => HookResult::block(refused),
        })
    }
}

#[cfg(test)]
fn check(attempt: &Attempt) -> Result<(), String> {
    judged(&Seen::default(), attempt, "")
}

fn judged(seen: &Seen, attempt: &Attempt, thread: &str) -> Result<(), String> {
    if attempt.read_only {
        return Ok(());
    }
    let root = resolve(attempt.root, "");
    if let Some(command) = attempt.args.get("command").and_then(Value::as_str) {
        if reads_only(command) {
            return Ok(());
        }
        let folder = attempt
            .paths
            .first()
            .map_or(root.clone(), |path| resolve(&root, path));
        let locks = mentioned(attempt.files, command, &folder);
        let mending = mends(seen, command, &folder);
        if !mending {
            commanded(&locks, command, &folder)?;
        }
        let mut watched = Vec::new();
        for lock in &locks {
            lock.files(attempt.files, &mut watched);
        }
        seen.note(attempt.files, thread, &watched, mending);
        return Ok(());
    }
    for path in attempt.paths.iter().map(|path| resolve(&root, path)) {
        if Lock::of(attempt.files, &path).is_some_and(|lock| lock.holds(&path)) {
            return Err(refused(&path));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
