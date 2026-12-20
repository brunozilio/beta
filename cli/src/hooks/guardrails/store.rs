use super::plain::refusal;
use super::workspace::{expanded, resolve, within};
use super::worktrees::configured::{OWN, mentioned};
use json::Value;
use sdk::{Attempt, Past};

pub(super) struct Store {
    home: String,
    user: String,
    asked: bool,
}

impl Store {
    pub(super) fn new(home: &str, user: &str) -> Store {
        let home = resolve(home, "");
        let user = user.trim_end_matches('/').to_string();
        let asked = !user.is_empty() && home == resolve(&user, &sys::brand::home());
        Store { home, user, asked }
    }

    fn refused(&self, homes: &[String], path: &str) -> bool {
        homes.iter().any(|home| {
            let own = |name: &&str| within(&format!("{home}/{name}"), path);
            within(home, path) && !(self.asked && OWN.iter().any(own))
        })
    }

    fn reached(&self, attempt: &Attempt) -> Vec<String> {
        let place = |base: &str, path: &str| {
            expanded(&self.user, base, path).unwrap_or_else(|| resolve(base, path))
        };
        let paths: Vec<String> = attempt
            .paths
            .iter()
            .map(|path| place(attempt.root, path))
            .collect();
        let Some(command) = attempt.args.get("command").and_then(Value::as_str) else {
            return paths;
        };
        if refusal(command).is_none() {
            return Vec::new();
        }
        let current = paths
            .first()
            .cloned()
            .unwrap_or_else(|| resolve(attempt.root, ""));
        let named = mentioned(command)
            .into_iter()
            .map(|named| place(&current, &named));
        std::iter::once(current.clone()).chain(named).collect()
    }

    pub(super) fn check(&self, attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        if attempt.read_only || self.home == "/" {
            return Ok(());
        }
        let homes = [
            self.home.clone(),
            resolve(&attempt.files.real(&self.home), ""),
        ];
        match self
            .reached(attempt)
            .into_iter()
            .find(|path| self.refused(&homes, path))
        {
            None => Ok(()),
            Some(path) => Err(format!(
                "{path} is inside {}, where the program keeps its own settings, sign-ins, people and records, which nothing a session runs may change; leave it alone, or tell the person what to change there so they do it themselves",
                self.home
            )),
        }
    }
}

#[cfg(test)]
mod tests;
