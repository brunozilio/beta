use super::places::placed;
use super::shared::repository;
use std::fs;
use std::path::{Path, PathBuf};

const POINTER: &str = ".git";
const WORKTREES: &str = "worktrees";
const OWN: &str = "config.worktree";
const KEPT: [&str; 3] = ["commondir", "gitdir", OWN];

pub(super) struct Linked {
    pub(super) common: PathBuf,
    admin: PathBuf,
}

pub(super) fn plain(path: &Path) -> bool {
    fs::canonicalize(path).is_ok_and(|real| real == path)
}

pub(super) fn linked(root: &Path) -> Option<Linked> {
    let pointer = root.join(POINTER);
    if !fs::symlink_metadata(&pointer).ok()?.is_file() {
        return None;
    }
    let text = fs::read_to_string(&pointer).ok()?;
    let named = root.join(text.strip_prefix("gitdir:")?.trim());
    let (name, holder) = (named.file_name()?, named.parent()?);
    if holder.file_name()? != WORKTREES {
        return None;
    }
    let common = fs::canonicalize(holder.parent()?).ok()?;
    let admin = common.join(WORKTREES).join(name);
    let back = fs::read_to_string(admin.join("gitdir")).ok()?;
    let back = fs::canonicalize(admin.join(back.trim())).ok()?;
    let ours = back == fs::canonicalize(&pointer).ok()?;
    let repository = common.ends_with(POINTER) && common.join("HEAD").is_file();
    (repository && ours && plain(&admin)).then_some(Linked { common, admin })
}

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

pub(super) fn worktrees(root: &Path) -> Result<(Vec<String>, Vec<PathBuf>), String> {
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
            mounts.extend(repository(&common)?);
            held.push(common);
        }
        mounts.extend(administration(&admin)?);
    }
    Ok((mounts, held))
}

#[cfg(test)]
mod tests;
