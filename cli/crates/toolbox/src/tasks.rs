use crate::worktree::linked;
use std::path::{Component, Path, PathBuf};

pub const BOARD: &str = "board";
pub const FOLDER: &str = "tasks";
pub const REVIEWED: &str = "reviewed";
pub const LOGS: &str = "logs";
const PROTOTYPE: &str = "prototype";
const PROTOTYPES: &str = "prototypes";
const COPIES: &str = "copies";
const SHOWN: &str = "shown";
pub const ANSWER: &str = "answer";

pub fn variable() -> String {
    sys::brand::variable("TASK")
}

pub fn frozen() -> String {
    sys::brand::variable("FROZEN")
}

pub fn draft() -> String {
    sys::brand::variable("DRAFT")
}

pub fn prototype(root: &Path) -> PathBuf {
    root.join(crate::brand::folder()).join(PROTOTYPE)
}

pub fn prototypes(board: &Path, root: &Path) -> PathBuf {
    let task = root.file_name().unwrap_or_default();
    board.join(PROTOTYPES).join(task)
}

pub fn copies(board: &Path, root: &Path) -> PathBuf {
    prototypes(board, root).join(COPIES)
}

pub fn shown(board: &Path, root: &Path) -> PathBuf {
    prototypes(board, root).join(SHOWN)
}

pub fn repositories(home: &Path, root: &Path) -> Vec<String> {
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    if holding(&real(home), &real(root)).is_none_or(|task| task != real(root)) {
        return Vec::new();
    }
    let inside = std::fs::read_dir(root).into_iter().flatten().flatten();
    let folders = inside.map(|entry| entry.path());
    let trees = folders.filter(|path| linked(path).is_some());
    let trees = trees.map(|path| path.to_string_lossy().into_owned());
    let mut trees: Vec<String> = trees.collect();
    trees.sort();
    trees
}

pub fn reviewed(home: &Path, root: &Path) -> Option<PathBuf> {
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let task = holding(home, root).or_else(|| holding(&real(home), &real(root)))?;
    Some(home.join(BOARD).join(REVIEWED).join(task.file_name()?))
}

pub fn holding(home: &Path, path: &Path) -> Option<PathBuf> {
    let tasks = home.join(BOARD).join(FOLDER);
    let mut inside = path.strip_prefix(&tasks).ok()?.components();
    let Some(Component::Normal(name)) = inside.next() else {
        return None;
    };
    inside
        .all(|part| matches!(part, Component::Normal(_)))
        .then(|| tasks.join(name))
}

pub fn logs(home: &Path, path: &Path) -> Option<PathBuf> {
    let task = holding(home, path)?;
    Some(home.join(BOARD).join(LOGS).join(task.file_name()?))
}

#[cfg(test)]
mod tests;
