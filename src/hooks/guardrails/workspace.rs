use sdk::{Attempt, Guardrail, Past};

pub struct Workspace;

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

fn inside(root: &str, path: &str) -> bool {
    if path.starts_with('~') {
        return false;
    }
    let root = resolve(root, "");
    let path = resolve(&root, path);
    path == root || root == "/" || path.starts_with(&format!("{root}/"))
}

fn scratch(root: &str, path: &str) -> bool {
    if path.starts_with('~') {
        return false;
    }
    let path = resolve(root, path);
    SCRATCH
        .iter()
        .any(|folder| path == *folder || path.starts_with(&format!("{folder}/")))
}

impl Guardrail for Workspace {
    fn name(&self) -> &'static str {
        "workspace"
    }

    fn check(&self, attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        match attempt
            .paths
            .iter()
            .find(|path| !inside(attempt.root, path) && !scratch(attempt.root, path))
        {
            None => Ok(()),
            Some(path) => Err(format!(
                "{path} is outside the workspace {}; work on files inside it, or in /tmp for scratch files",
                attempt.root
            )),
        }
    }
}

#[cfg(test)]
mod tests;
