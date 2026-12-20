mod targets;

use super::network::sends;
use crate::hooks::guardrails::commands::{all, launched, program};
use crate::hooks::guardrails::operands::following;
use crate::hooks::guardrails::secrets::lexer::{ANY, Token};
use crate::hooks::guardrails::{LOOSE, pieces, resolve};
use sdk::ports::Files;
use std::sync::{Mutex, MutexGuard, PoisonError};

pub use targets::targets;

const MOST: usize = 1_024;
const MOVES: [&str; 3] = ["cd", "pushd", "chdir"];

pub struct Place<'a> {
    pub folder: &'a str,
    pub files: &'a dyn Files,
}

impl Place<'_> {
    pub fn real(&self, word: &str) -> String {
        self.files.real(&resolve(self.folder, word))
    }
}

#[derive(Default)]
pub struct Written(Mutex<Vec<(String, String)>>);

impl Written {
    fn held(&self) -> MutexGuard<'_, Vec<(String, String)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn keep(&self, paths: &[String], code: &str) {
        let mut kept = self.held();
        for path in paths {
            if kept.iter().any(|(known, _)| known == path) {
                continue;
            }
            if kept.len() >= MOST {
                kept.remove(0);
            }
            kept.push((path.clone(), code.to_string()));
        }
    }

    pub fn forget(&self) {
        self.held().clear();
    }

    pub fn among(&self, paths: &[String]) -> Option<(String, String)> {
        let kept = self.held();
        let found = kept.iter().find(|(path, _)| paths.contains(path));
        found.cloned()
    }

    pub fn named(&self, command: &str, place: &Place) -> Option<(String, String)> {
        let kept = self.held().clone();
        if kept.is_empty() {
            return None;
        }
        words(command).iter().find_map(|(word, sender)| {
            candidates(word).find_map(|name| hit(&kept, name, *sender, place))
        })
    }
}

fn words(command: &str) -> Vec<(String, bool)> {
    let mut found = Vec::new();
    for words in all(command) {
        let moves = program(&words).is_some_and(|(name, _)| MOVES.contains(&name));
        let sender = launched(&words)
            .into_iter()
            .any(|(name, rest)| sends(name, rest));
        if !moves {
            found.extend(words.into_iter().map(|word| (word, sender)));
        }
    }
    let sources = following(command, &Token::ReadFrom);
    found.extend(sources.into_iter().map(|word| (word, false)));
    found
}

fn candidates(word: &str) -> impl Iterator<Item = &str> {
    let attached = word.rsplit_once('@').map(|(_, rest)| rest);
    let assigned = word.split_once('=').map(|(_, rest)| rest);
    let whole = [Some(word), attached, assigned].into_iter().flatten();
    pieces(word).chain(whole).filter(|name| !name.is_empty())
}

fn stem(prefix: &str, place: &Place) -> (String, bool) {
    let (folder, partial) = match prefix.rsplit_once('/') {
        Some(("", partial)) => ("/", partial),
        Some(split) => split,
        None => ("", prefix),
    };
    let real = place.real(folder);
    let stem = format!("{}/{partial}", real.trim_end_matches('/'));
    (stem, partial.is_empty())
}

fn hit(
    kept: &[(String, String)],
    name: &str,
    sender: bool,
    place: &Place,
) -> Option<(String, String)> {
    let found = match name.find(LOOSE) {
        Some(_) if name.contains(ANY) => None,
        Some(at) => {
            let (stem, whole) = stem(&name[..at], place);
            let open = sender || !whole;
            kept.iter()
                .find(|(path, _)| open && path.starts_with(&stem))
        }
        None => {
            let real = place.real(name);
            let under = format!("{}/", real.trim_end_matches('/'));
            let holds = |path: &String| sender && under != "/" && path.starts_with(&under);
            kept.iter().find(|(path, _)| *path == real || holds(path))
        }
    };
    found.cloned()
}

#[cfg(test)]
mod tests;
