use super::workspace::resolve;
use super::worktrees::worktrees;
use super::writes::writes;
use json::Value;
use sdk::ports::Files;
use sdk::{Attempt, Guardrail, Past};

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

    fn named_in(&self, command: &str) -> bool {
        let list = self.list.rsplit('/').next().unwrap_or(&self.list);
        command.contains(list)
            || self
                .paths
                .iter()
                .any(|held| command.contains(held.as_str()))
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

impl Guardrail for Frozen {
    fn name(&self) -> &'static str {
        "frozen"
    }

    fn check(&self, attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        if attempt.read_only {
            return Ok(());
        }
        let root = resolve(attempt.root, "");
        if let Some(command) = attempt.args.get("command").and_then(Value::as_str) {
            if !writes(command) {
                return Ok(());
            }
            let folder = attempt
                .paths
                .first()
                .map_or(root.clone(), |path| resolve(&root, path));
            return match mentioned(attempt.files, command, &folder)
                .into_iter()
                .find(|lock| lock.named_in(command))
            {
                Some(lock) => Err(refused(&lock.list)),
                None => Ok(()),
            };
        }
        for path in attempt.paths.iter().map(|path| resolve(&root, path)) {
            if Lock::of(attempt.files, &path).is_some_and(|lock| lock.holds(&path)) {
                return Err(refused(&path));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
