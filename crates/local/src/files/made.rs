use sdk::ports::Random as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const TOKEN: usize = 12;

fn linked() -> io::Error {
    io::Error::other(
        "a folder on its way was replaced by a link after the path was checked, so nothing was written; ask again",
    )
}

fn own(place: &Path) -> bool {
    let folder = fs::symlink_metadata(place).is_ok_and(|meta| meta.is_dir());
    folder && fs::canonicalize(place).is_ok_and(|real| real == place)
}

fn fresh(parent: &Path) -> io::Result<PathBuf> {
    let token = crate::random::Random.token(TOKEN);
    let temp = parent.join(format!(".{token}.tmp"));
    fs::create_dir(&temp)?;
    if own(&temp) {
        return Ok(temp);
    }
    let _ = fs::remove_dir(&temp);
    Err(linked())
}

fn settle(temp: &Path, place: &Path) -> io::Result<()> {
    let moved = fs::rename(temp, place);
    if moved.is_err() {
        let _ = fs::remove_dir(temp);
    }
    match (moved, own(place)) {
        (_, true) => Ok(()),
        (Ok(()), false) => {
            let _ = fs::remove_dir(place);
            Err(linked())
        }
        (Err(_), false) if fs::symlink_metadata(place).is_ok() => Err(linked()),
        (Err(error), false) => Err(error),
    }
}

fn step(place: &Path) -> io::Result<()> {
    if fs::symlink_metadata(place).is_ok() {
        return match own(place) {
            true => Ok(()),
            false => Err(linked()),
        };
    }
    match place.parent() {
        Some(parent) => settle(&fresh(parent)?, place),
        None => Err(linked()),
    }
}

pub fn folders(parent: &Path, judged: bool) -> io::Result<()> {
    if !judged {
        return fs::create_dir_all(parent);
    }
    let mut missing = Vec::new();
    let mut known = parent;
    while fs::symlink_metadata(known).is_err() {
        let (Some(name), Some(above)) = (known.file_name(), known.parent()) else {
            break;
        };
        missing.push(name);
        known = above;
    }
    if missing.is_empty() {
        return Ok(());
    }
    if !own(known) {
        return Err(linked());
    }
    let mut place = known.to_path_buf();
    for name in missing.iter().rev() {
        place.push(name);
        step(&place)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
