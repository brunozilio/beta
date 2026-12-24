mod beneath;
pub(crate) mod globbed;
pub(crate) use toolbox::shell::lexer;
mod reads;

use crate::hooks::guardrails::workspace::resolve;
use json::Value;
use sdk::ports::Files;
use sdk::{Attempt, Past};

const SHARED: &str = "credentials";
const NAMES: [&str; 7] = [
    ".env",
    "grants.json",
    ".netrc",
    ".npmrc",
    "id_rsa",
    "id_ed25519",
    SHARED,
];
const ENDINGS: [&str; 3] = [".pem", ".key", ".p12"];
const FOLDERS: [&str; 3] = [".ssh", ".aws", ".gnupg"];
const TEMPLATES: [&str; 3] = [".example", ".sample", ".template"];
const STORES: [&str; 4] = ["grants.json", "config.json", "remote", "browser"];

pub struct Secrets {
    pub home: String,
    pub store: String,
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

fn plain_folder(files: &dyn Files, path: &str) -> bool {
    let path = path.trim_end_matches('/');
    let named = path.rsplit('/').next().unwrap_or(path);
    named.eq_ignore_ascii_case(SHARED)
        && !protected(&format!("{path}/any"))
        && files.list(path).is_ok()
}

impl Secrets {
    fn kept(&self, files: &dyn Files, path: &str) -> bool {
        let path = path.to_lowercase();
        let stores = [self.store.clone(), files.real(&self.store)];
        let inside = |store: &String| {
            let store = store.trim_end_matches('/').to_lowercase();
            let rest = path
                .strip_prefix(&store)
                .and_then(|rest| rest.strip_prefix('/'));
            let first = rest.and_then(|rest| rest.split('/').next());
            !store.is_empty() && first.is_some_and(|first| STORES.contains(&first))
        };
        stores.iter().any(inside)
    }

    fn guarded(&self, files: &dyn Files, path: &str) -> bool {
        (protected(path) && !plain_folder(files, path)) || self.kept(files, path)
    }

    fn held(&self, files: &dyn Files, path: &str) -> bool {
        self.guarded(files, path) || self.guarded(files, &files.real(path))
    }

    fn read_by(&self, attempt: &Attempt) -> Result<Option<String>, String> {
        let Some(command) = attempt.args.get("command").and_then(Value::as_str) else {
            return Ok(None);
        };
        let folder = match attempt.paths.first() {
            Some(folder) => resolve(attempt.root, folder),
            None => attempt.root.to_string(),
        };
        let files = attempt.files;
        let secret = |path: &String| files.exists(path) && self.held(files, path);
        let mut read = reads::reads(command, &folder, &self.home);
        let entered = reads::entered(command, &folder, &self.home);
        read.paths.extend(entered.paths);
        read.patterns.extend(entered.patterns);
        read.folders.extend(entered.folders);
        let fitting = |pattern: &String| globbed::expand(files, pattern);
        let matched: Vec<String> = read.patterns.iter().flat_map(fitting).collect();
        let mut found = read.paths.into_iter().chain(matched).find(secret);
        for whole in &read.folders {
            if found.is_none() {
                found = beneath::found(files, whole, &|path| self.held(files, path))?;
            }
        }
        let inside = |found: String| match found.strip_prefix(&format!("{}/", attempt.root)) {
            Some(inside) => inside.to_string(),
            None => found,
        };
        Ok(found.map(inside))
    }
}

impl Secrets {
    pub(super) fn check(&self, attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        let files = attempt.files;
        if let Some(path) = attempt.paths.iter().find(|path| self.guarded(files, path)) {
            return Err(format!(
                "{path} usually holds credentials; ask the person to handle it themselves"
            ));
        }
        match self.read_by(attempt)? {
            None => Ok(()),
            Some(word) => Err(format!(
                "this command reads {word}, a protected file that usually holds credentials, and secrets must not enter the conversation; ask the person to handle it themselves"
            )),
        }
    }
}

#[cfg(test)]
mod tests;
