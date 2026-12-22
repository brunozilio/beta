use std::fs;
use std::path::{Path, PathBuf};

pub const POINTER: &str = ".git";
const WORKTREES: &str = "worktrees";

pub struct Linked {
    pub common: PathBuf,
    pub admin: PathBuf,
}

pub fn plain(path: &Path) -> bool {
    fs::canonicalize(path).is_ok_and(|real| real == path)
}

pub fn linked(root: &Path) -> Option<Linked> {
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
