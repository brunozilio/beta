use builtin::hooks::guardrails::touched::{self, Named};
use builtin::hooks::guardrails::{LOOSE, alike, resolve, worktrees};
use builtin::tools::reads_only;
use json::Value;
use sdk::Attempt;
use sdk::hook::{Event, Hook, HookCtx, HookResult};
use sdk::ports::Files;

const LIST: &str = ".frozen";

pub struct Frozen;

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

fn commanded(files: &dyn Files, command: &str, folder: &str) -> Result<(), String> {
    let locks = mentioned(files, command, folder);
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

impl Hook for Frozen {
    fn name(&self) -> &str {
        "frozen"
    }

    fn event(&self) -> &str {
        "PreToolUse"
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let Event::PreToolUse { attempt, .. } = event else {
            return Ok(HookResult::default());
        };
        Ok(match check(attempt) {
            Ok(()) => HookResult::default(),
            Err(refused) => HookResult::block(refused),
        })
    }
}

fn check(attempt: &Attempt) -> Result<(), String> {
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
        return commanded(attempt.files, command, &folder);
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
