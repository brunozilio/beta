use super::commands::{all, program};
use super::operands::{plain, written};
use super::plain::reads;
use super::touched::{Rewrite, rewrite};
use super::workspace::{expanded, resolve};
use json::Value;
use sdk::{Attempt, Past};

const MOVES: [&str; 2] = ["cd", "pushd"];
const HOMES: [&str; 2] = ["${HOME}", "$HOME"];
const DEVICES: &str = "/dev/";

pub struct Linked {
    pub home: String,
}

pub(super) fn other(name: &str, rest: &[String]) -> Vec<String> {
    if name == "truncate" {
        return plain(rest).into_iter().cloned().collect();
    }
    match rewrite(name, rest) {
        Some(Rewrite::Paths(paths)) => paths,
        _ => Vec::new(),
    }
}

impl Linked {
    fn placed(&self, folder: &str, word: &str) -> String {
        let home = HOMES.iter().find_map(|home| word.strip_prefix(home));
        let word = home.map_or_else(|| word.to_string(), |rest| format!("~{rest}"));
        expanded(&self.home, folder, &word).unwrap_or_else(|| resolve(folder, &word))
    }

    fn folders(&self, command: &str, start: &str) -> Vec<String> {
        let mut found = vec![start.to_string()];
        for words in all(command) {
            let moved = program(&words).filter(|(name, _)| MOVES.contains(name));
            let to = moved.and_then(|(_, rest)| rest.iter().find(|word| !word.starts_with('-')));
            let last = found.last().cloned().unwrap_or_default();
            found.extend(to.map(|to| self.placed(&last, to)));
        }
        found
    }

    fn written(&self, attempt: &Attempt) -> Option<String> {
        let command = attempt.args.get("command").and_then(Value::as_str)?;
        if attempt.read_only || reads(command) {
            return None;
        }
        let start = match attempt.paths.first() {
            Some(folder) => resolve(attempt.root, folder),
            None => resolve(attempt.root, ""),
        };
        let folders = self.folders(command, &start);
        let targets = written(command, false, other);
        let places = folders.iter().flat_map(|folder| {
            let placed = |word: &String| self.placed(folder, word);
            targets.iter().map(placed)
        });
        let shared = |path: &String| attempt.files.links(path).is_ok_and(|names| names > 1);
        places
            .filter(|path| !path.starts_with(DEVICES))
            .find(shared)
    }
}

impl Linked {
    pub(super) fn check(&self, attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        match self.written(attempt) {
            None => Ok(()),
            Some(path) => Err(format!(
                "this command writes {path} in place, and that file has another name elsewhere (a hard link), so the write would change that one too; copy it to a new file and move the copy over this name (`cp -p {path} {path}.new && mv {path}.new {path}`), then run the command again"
            )),
        }
    }
}

#[cfg(test)]
mod tests;
