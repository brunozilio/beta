use super::commands::{all, base, layers, program};
use super::plain::reads;
use super::secrets::lexer::{LOOSE, Token, tokens};
use super::touched::{Rewrite, rewrite};
use super::workspace::{expanded, resolve};
use json::Value;
use sdk::{Attempt, Past};

const WHOLE: [&str; 2] = ["tee", "truncate"];
const EDITORS: [&str; 2] = ["sed", "perl"];
const MOVES: [&str; 2] = ["cd", "pushd"];
const HOMES: [&str; 2] = ["${HOME}", "$HOME"];
const DEVICES: &str = "/dev/";

pub struct Linked {
    pub home: String,
}

fn redirected(command: &str) -> Vec<String> {
    let mut found = Vec::new();
    for layer in layers(command) {
        let mut wanted = false;
        for token in tokens(&layer) {
            match token {
                Token::Word(word) if std::mem::take(&mut wanted) => found.push(word),
                other => wanted = other == Token::NotRead,
            }
        }
    }
    found
}

fn copied(plain: &[&String]) -> Vec<String> {
    let Some((landing, sources)) = plain.split_last() else {
        return Vec::new();
    };
    let inside = sources
        .iter()
        .map(|source| format!("{landing}/{}", base(source.trim_end_matches('/'))));
    std::iter::once((*landing).clone()).chain(inside).collect()
}

fn in_place(rest: &[String]) -> bool {
    rest.iter().any(|word| match word.strip_prefix('-') {
        Some(long) if long.starts_with('-') => long.starts_with("-in-place"),
        Some(short) => short.contains('i'),
        None => false,
    })
}

fn written_by(name: &str, rest: &[String]) -> Vec<String> {
    let plain: Vec<&String> = rest.iter().filter(|word| !word.starts_with('-')).collect();
    let all = || plain.iter().map(|word| (*word).clone()).collect();
    match name {
        "cp" => copied(&plain),
        "dd" => {
            let outputs = rest.iter().filter_map(|word| word.strip_prefix("of="));
            outputs.map(str::to_string).collect()
        }
        _ if WHOLE.contains(&name) => all(),
        _ if EDITORS.contains(&name) && in_place(rest) => all(),
        _ => match rewrite(name, rest) {
            Some(Rewrite::Paths(paths)) => paths,
            _ => Vec::new(),
        },
    }
}

fn targets(command: &str) -> Vec<String> {
    let commands = all(command);
    let programs = commands.iter().filter_map(|words| program(words));
    let by = programs.flat_map(|(name, rest)| written_by(name, rest));
    let known = |word: &String| {
        let number = word.chars().all(|each| each.is_ascii_digit());
        !number && !word.contains(LOOSE)
    };
    redirected(command)
        .into_iter()
        .chain(by)
        .filter(known)
        .collect()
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
        let targets = targets(command);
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
