use std::path::{Component, Path, PathBuf};

pub const BOARD: &str = "board";
pub const FOLDER: &str = "tasks";
pub const LOGS: &str = "logs";

pub fn variable() -> String {
    sys::brand::variable("TASK")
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
