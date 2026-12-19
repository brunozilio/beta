use super::walk;
use rustix::fs::{self, AtFlags, Dir, FileType};
use sdk::ports::Entry;
use std::ffi::OsStr;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

fn linked() -> io::Error {
    io::Error::other(
        "it or a folder on its way was replaced by a link after the path was checked, so nothing was listed; ask again",
    )
}

fn entry(base: &Path, name: &OsStr, folder: bool) -> Entry {
    Entry {
        path: base.join(name).to_string_lossy().into_owned(),
        folder,
    }
}

fn followed(base: &Path) -> io::Result<Vec<Entry>> {
    let read = std::fs::read_dir(base)?;
    let found = read.flatten();
    Ok(found
        .map(|each| entry(base, &each.file_name(), each.path().is_dir()))
        .collect())
}

fn held(base: &Path) -> io::Result<Vec<Entry>> {
    let folder = walk::real(base, false, linked)?;
    let mut entries = Vec::new();
    for found in Dir::new(walk::listed(&folder)?)? {
        let found = found?;
        let name = OsStr::from_bytes(found.file_name().to_bytes());
        if name == "." || name == ".." {
            continue;
        }
        let inside = fs::statat(&folder, name, AtFlags::empty());
        let kind = inside.map(|meta| FileType::from_raw_mode(meta.st_mode));
        entries.push(entry(base, name, kind == Ok(FileType::Directory)));
    }
    Ok(entries)
}

pub fn entries(base: &Path, judged: bool) -> io::Result<Vec<Entry>> {
    let mut entries = match judged {
        true => held(base)?,
        false => followed(base)?,
    };
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(entries)
}

#[cfg(test)]
mod tests;
