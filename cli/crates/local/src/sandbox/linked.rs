use super::places::placed;
use super::shared::repository;
use std::fs;
use std::path::{Path, PathBuf};
use toolbox::worktree::{Linked, POINTER, linked, plain};

const OWN: &str = "config.worktree";
const KEPT: [&str; 3] = ["commondir", "gitdir", OWN];

fn trees(root: &Path) -> Vec<PathBuf> {
    let inside = fs::read_dir(root).into_iter().flatten().flatten();
    let mut trees: Vec<PathBuf> = inside
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .collect();
    trees.sort();
    trees.insert(0, root.to_path_buf());
    trees
}

pub(super) fn mounted(source: &Path, target: &Path, only_read: bool) -> Result<String, String> {
    let (source, target) = (source.to_string_lossy(), target.to_string_lossy());
    placed((&source, &target), only_read)
}

fn same(path: &Path, only_read: bool) -> Result<String, String> {
    mounted(path, path, only_read)
}

fn administration(admin: &Path) -> Result<Vec<String>, String> {
    let _ = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(admin.join(OWN));
    let mut mounts = vec![same(admin, false)?];
    for name in KEPT {
        let file = admin.join(name);
        if !plain(&file) {
            return Err(format!(
                "the sandbox cannot hold {}, which is not a plain file; ask the person to look at that worktree",
                file.display()
            ));
        }
        mounts.push(same(&file, true)?);
    }
    Ok(mounts)
}

pub(super) fn worktrees(root: &Path, logs: &Path) -> Result<(Vec<String>, Vec<PathBuf>), String> {
    let mut mounts = Vec::new();
    let mut held: Vec<PathBuf> = Vec::new();
    for tree in trees(root) {
        let Some(Linked { common, admin }) = linked(&tree) else {
            continue;
        };
        if common.starts_with(root) {
            continue;
        }
        if tree != root {
            mounts.push(same(&tree, false)?);
        }
        mounts.push(same(&tree.join(POINTER), true)?);
        if !held.contains(&common) {
            mounts.extend(repository(
                &common,
                &logs.join(tree.file_name().unwrap_or_default()),
            )?);
            held.push(common);
        }
        mounts.extend(administration(&admin)?);
    }
    Ok((mounts, held))
}

#[cfg(test)]
mod tests;
