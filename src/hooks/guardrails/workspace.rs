use sdk::ports::Files;
use sdk::{Attempt, Guardrail, Past};
use std::sync::{Mutex, PoisonError};

pub struct Workspace {
    home: String,
    added: Mutex<Vec<String>>,
}

const SCRATCH: [&str; 2] = ["/tmp", "/private/tmp"];

pub(crate) fn resolve(root: &str, path: &str) -> String {
    let joined = if path.starts_with('/') {
        path.to_string()
    } else {
        format!("{root}/{path}")
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            name => parts.push(name),
        }
    }
    format!("/{}", parts.join("/"))
}

pub(crate) fn expanded(home: &str, root: &str, path: &str) -> Option<String> {
    let path = match path.strip_prefix('~') {
        None => path.to_string(),
        Some(rest) if !home.is_empty() && (rest.is_empty() || rest.starts_with('/')) => {
            format!("{home}{rest}")
        }
        Some(_) => return None,
    };
    Some(resolve(root, &path))
}

fn within(folder: &str, path: &str) -> bool {
    let folder = resolve(folder, "");
    path == folder || folder == "/" || path.starts_with(&format!("{folder}/"))
}

impl Workspace {
    pub fn new(home: &str) -> Workspace {
        Workspace {
            home: home.trim_end_matches('/').to_string(),
            added: Mutex::new(Vec::new()),
        }
    }

    fn reached(&self, root: &str, path: &str) -> bool {
        let Some(path) = expanded(&self.home, root, path) else {
            return false;
        };
        let added = self.added.lock().unwrap_or_else(PoisonError::into_inner);
        within(root, &path)
            || SCRATCH.iter().any(|folder| within(folder, &path))
            || added.iter().any(|folder| within(folder, &path))
    }
}

impl Guardrail for Workspace {
    fn name(&self) -> &'static str {
        "workspace"
    }

    fn widen(&self, folder: &str, _files: &dyn Files) {
        let mut added = self.added.lock().unwrap_or_else(PoisonError::into_inner);
        if !added.iter().any(|each| each == folder) {
            added.push(folder.to_string());
        }
    }

    fn check(&self, attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        match attempt
            .paths
            .iter()
            .find(|path| !self.reached(attempt.root, path))
        {
            None => Ok(()),
            Some(path) => Err(format!(
                "{path} is outside the workspace {}; work on files inside it, or in /tmp for scratch files. When the task belongs in that folder, ask the person to add it to the workspace with RunSlashCommand and `/add-dir <folder>`, naming the folder by its absolute path, instead of asking them to open another session",
                attempt.root
            )),
        }
    }
}

#[cfg(test)]
mod tests;
