mod made;
mod settings;

use super::moves::pieces;
use super::secrets::globbed::alike;
use super::secrets::lexer::{LOOSE, Token, tokens};
use super::spelled::every;
use super::workspace::{expanded, resolve};
use json::Value;
use sdk::Attempt;
use sdk::ports::Files;

const NAME: &str = ".git";
const HEAD: &str = "HEAD";
const STORES: [&str; 2] = ["objects", "commondir"];

pub struct GitFolders {
    home: String,
}

fn named_git(component: &str) -> bool {
    let lower = component.to_lowercase();
    lower.chars().any(|c| !LOOSE.contains(&c)) && alike(&lower, NAME)
}

fn mentioned(command: &str) -> Vec<String> {
    let home = command.replace("${HOME}", "~").replace("$HOME", "~");
    let mut found: Vec<String> = Vec::new();
    for token in tokens(&home) {
        let Token::Word(word) = token else {
            continue;
        };
        for piece in pieces(&word) {
            if !found.iter().any(|each| each == piece) {
                found.push(piece.to_string());
            }
        }
    }
    found
}

fn store(files: &dyn Files, folder: &str) -> bool {
    let at = |name: &str| format!("{folder}/{name}");
    files.exists(&at(HEAD)) && STORES.iter().any(|name| files.exists(&at(name)))
}

fn inside(files: &dyn Files, path: &str, seen: &mut Vec<String>) -> bool {
    if path.split('/').any(named_git) {
        return true;
    }
    let mut folder = path.trim_end_matches('/').to_string();
    while !folder.is_empty() && !seen.contains(&folder) {
        if store(files, &folder) {
            return true;
        }
        seen.push(folder.clone());
        match folder.rfind('/') {
            Some(at) => folder.truncate(at),
            None => return false,
        }
    }
    false
}

impl GitFolders {
    pub fn new(home: &str) -> GitFolders {
        GitFolders {
            home: home.trim_end_matches('/').to_string(),
        }
    }

    fn placed(&self, base: &str, path: &str) -> String {
        expanded(&self.home, base, path).unwrap_or_else(|| resolve(base, path))
    }

    pub(super) fn confirm(&self, attempt: &Attempt) -> Option<String> {
        let command = attempt.args.get("command").and_then(Value::as_str);
        if let Some(key) = command.and_then(settings::set) {
            let what = match key.as_str() {
                settings::EDITOR => "any git setting, in an editor".to_string(),
                key => format!("the git setting {key}"),
            };
            return Some(format!(
                "this sets {what}, which makes later git commands run a program. Accept only if you asked for this"
            ));
        }
        if attempt.read_only {
            return None;
        }
        let declared: Vec<String> = attempt
            .paths
            .iter()
            .map(|path| self.placed(attempt.root, path))
            .collect();
        let place = declared
            .first()
            .cloned()
            .unwrap_or_else(|| resolve(attempt.root, ""));
        let made = command.map(made::folders).unwrap_or_default();
        let own = |piece: &String| {
            let written = every(command.unwrap_or_default(), piece);
            !written.is_empty() && written.iter().all(|each| made::below(&made, each))
        };
        let named = command.map(mentioned).unwrap_or_default().into_iter();
        let named = named.filter(|piece| !own(piece));
        let mut seen = Vec::new();
        let mut held = |path: &String| inside(attempt.files, path, &mut seen);
        let shown = match declared.iter().find(|path| held(path)) {
            Some(path) => path.clone(),
            None => {
                let mut named = named.map(|piece| (self.placed(&place, &piece), piece));
                let (path, piece) = named.find(|(path, _)| held(path))?;
                match piece.contains(LOOSE) {
                    true => every(command.unwrap_or_default(), &piece).join(", "),
                    false => path,
                }
            }
        };
        Some(format!(
            "this writes in {shown}, inside a git folder, where a change can make later git commands run a program. Accept only if you asked for this"
        ))
    }
}

#[cfg(test)]
mod tests;
