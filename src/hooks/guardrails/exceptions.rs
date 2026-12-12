use crate::tools::glob::Glob;
use json::Value;

const KEY: &str = "worktree_exceptions";

pub struct Exception {
    folder: String,
    glob: Glob,
}

impl Exception {
    pub fn covers(&self, path: &str) -> bool {
        let inside = path
            .strip_prefix(&self.folder)
            .and_then(|rest| rest.strip_prefix('/'));
        inside.is_some_and(|relative| !git(relative) && self.glob.matches(relative))
    }
}

fn git(relative: &str) -> bool {
    relative == ".git" || relative.starts_with(".git/") || relative.contains("/.git/")
}

fn placed(entry: &Value) -> Option<Exception> {
    let folder = entry.get("folder").and_then(Value::as_str)?;
    let pattern = entry.get("pattern").and_then(Value::as_str)?.trim();
    if pattern.is_empty() {
        return None;
    }
    Some(Exception {
        folder: folder.trim_end_matches('/').to_string(),
        glob: Glob::new(pattern).ok()?,
    })
}

pub fn team(config: &Value) -> Vec<Exception> {
    let listed = config.get(KEY).and_then(Value::as_array);
    listed
        .unwrap_or_default()
        .iter()
        .filter_map(placed)
        .collect()
}

#[cfg(test)]
mod tests;
