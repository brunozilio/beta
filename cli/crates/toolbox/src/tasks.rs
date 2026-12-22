use std::path::{Component, Path, PathBuf};

pub const BOARD: &str = "board";
pub const FOLDER: &str = "tasks";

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

#[cfg(test)]
mod tests;
