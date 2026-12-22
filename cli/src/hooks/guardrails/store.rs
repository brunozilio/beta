mod task;

use super::plain::refusal;
use super::scratch::INSIDE;
use super::workspace::{expanded, resolve, within};
use super::worktrees::configured::{OWN, mentioned};
use json::Value;
use sdk::{Attempt, Past};
use task::{Task, landed, words};
use toolbox::worktree::POINTER;

pub(super) struct Store {
    home: String,
    user: String,
    asked: bool,
    inside: bool,
}

impl Store {
    pub(super) fn new(home: &str, user: &str) -> Store {
        let home = resolve(home, "");
        let user = user.trim_end_matches('/').to_string();
        let asked = !user.is_empty() && home == resolve(&user, &sys::brand::home());
        Store {
            home,
            user,
            asked,
            inside: false,
        }
    }

    pub(super) fn inside(self, inside: bool) -> Store {
        Store { inside, ..self }
    }

    fn held(&self, attempt: &Attempt, path: &str) -> bool {
        let contained = self.inside && INSIDE.contains(&attempt.tool);
        !contained || path.split('/').any(|part| part == POINTER)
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

    fn whole(&self, base: &str, path: &str) -> String {
        let below = path.strip_prefix('~');
        match below.filter(|rest| rest.is_empty() || rest.starts_with('/')) {
            Some(rest) => format!("{}{rest}", self.user),
            None if path.starts_with('/') => path.to_string(),
            None => format!("{base}/{path}"),
        }
    }

    fn strayed(&self, attempt: &Attempt, homes: &[String], task: &Task) -> Option<String> {
        let declared = attempt.paths.iter();
        let mut reached: Vec<String> = declared
            .map(|path| self.whole(attempt.root, path))
            .collect();
        if let Some(command) = attempt.args.get("command").and_then(Value::as_str) {
            let place = reached.first().map_or(attempt.root, String::as_str);
            let named = words(command).into_iter();
            let named: Vec<String> = named.map(|word| self.whole(place, &word)).collect();
            reached.extend(named);
        }
        let outside = |path: &String| {
            let ours = homes.iter().any(|home| within(home, path));
            ours && !task.holds(path) && self.held(attempt, path)
        };
        reached
            .iter()
            .flat_map(|path| [resolve(path, ""), landed(attempt.files, path)])
            .find(outside)
    }

    pub(super) fn check(&self, attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        if attempt.read_only || self.home == "/" {
            return Ok(());
        }
        let homes = [
            self.home.clone(),
            resolve(&attempt.files.real(&self.home), ""),
        ];
        let found = match Task::of(attempt.files, &homes, attempt.root) {
            Some(task) => self.strayed(attempt, &homes, &task),
            None => self
                .reached(attempt)
                .into_iter()
                .find(|path| self.held(attempt, path) && self.refused(&homes, path)),
        };
        match found {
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
