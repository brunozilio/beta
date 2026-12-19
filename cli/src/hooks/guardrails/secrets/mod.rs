pub(crate) mod globbed;
pub(crate) mod lexer;
mod reads;

use crate::hooks::guardrails::workspace::resolve;
use json::Value;
use sdk::{Attempt, Past};

const NAMES: [&str; 6] = [
    ".env",
    ".netrc",
    ".npmrc",
    "id_rsa",
    "id_ed25519",
    "credentials",
];
const ENDINGS: [&str; 3] = [".pem", ".key", ".p12"];
const FOLDERS: [&str; 3] = [".ssh", ".aws", ".gnupg"];
const TEMPLATES: [&str; 3] = [".example", ".sample", ".template"];

pub struct Secrets {
    pub home: String,
}

pub fn protected(path: &str) -> bool {
    let lower = path.to_lowercase();
    let mut parts: Vec<&str> = lower.split('/').filter(|part| !part.is_empty()).collect();
    let Some(file) = parts.pop() else {
        return false;
    };
    if TEMPLATES.iter().any(|ending| file.ends_with(ending)) {
        return false;
    }
    let ends = |ending: &&str| file.len() > ending.len() && file.ends_with(ending);
    parts.iter().any(|folder| FOLDERS.contains(folder))
        || FOLDERS.contains(&file)
        || NAMES.contains(&file)
        || file.starts_with(".env.")
        || ENDINGS.iter().any(ends)
}

impl Secrets {
    fn read_by(&self, attempt: &Attempt) -> Option<String> {
        let command = attempt.args.get("command").and_then(Value::as_str)?;
        let folder = match attempt.paths.first() {
            Some(folder) => resolve(attempt.root, folder),
            None => attempt.root.to_string(),
        };
        let files = attempt.files;
        let secret =
            |path: &String| files.exists(path) && (protected(path) || protected(&files.real(path)));
        let read = reads::reads(command, &folder, &self.home);
        let fitting = |pattern: &String| globbed::expand(files, pattern);
        let matched: Vec<String> = read.patterns.iter().flat_map(fitting).collect();
        let found = read.paths.into_iter().chain(matched).find(secret)?;
        let inside = found.strip_prefix(&format!("{}/", attempt.root));
        Some(inside.map_or_else(|| found.clone(), str::to_string))
    }
}

impl Secrets {
    pub(super) fn check(&self, attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        if let Some(path) = attempt.paths.iter().find(|path| protected(path)) {
            return Err(format!(
                "{path} usually holds credentials; ask the person to handle it themselves"
            ));
        }
        match self.read_by(attempt) {
            None => Ok(()),
            Some(word) => Err(format!(
                "this command reads {word}, a protected file that usually holds credentials, and secrets must not enter the conversation; ask the person to handle it themselves"
            )),
        }
    }
}

#[cfg(test)]
mod tests;
