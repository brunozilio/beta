use std::ffi::OsString;
use std::fs;
use std::path::{Component, Path, PathBuf};

const HOPS: usize = 40;

pub fn real(path: &Path) -> PathBuf {
    let normal = lexical(path);
    fs::canonicalize(&normal).unwrap_or_else(|_| settled(&walked(&normal)))
}

pub fn lexical(path: &Path) -> PathBuf {
    let mut whole = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => climb(&mut whole),
            other => whole.push(other),
        }
    }
    whole
}

fn climb(whole: &mut PathBuf) {
    let named = matches!(whole.components().next_back(), Some(Component::Normal(_)));
    if named {
        whole.pop();
    } else if !whole.has_root() {
        whole.push("..");
    }
}

fn parts(path: &Path) -> impl DoubleEndedIterator<Item = OsString> + '_ {
    path.components()
        .map(|part| part.as_os_str().to_os_string())
}

fn walked(path: &Path) -> PathBuf {
    let mut pending: Vec<OsString> = parts(path).rev().collect();
    let mut whole = PathBuf::new();
    let mut hops = HOPS;
    while let Some(part) = pending.pop() {
        if part == ".." {
            climb(&mut whole);
            continue;
        }
        let next = whole.join(&part);
        match fs::read_link(&next) {
            Ok(target) if hops > 0 => {
                hops -= 1;
                pending.extend(parts(&target).rev());
            }
            _ => whole = next,
        }
    }
    whole
}

fn settled(path: &Path) -> PathBuf {
    let mut missing = Vec::new();
    for known in path.ancestors() {
        if let Ok(real) = fs::canonicalize(known) {
            return missing
                .iter()
                .rev()
                .fold(real, |whole, name| whole.join(name));
        }
        missing.extend(known.file_name());
    }
    path.to_path_buf()
}

pub fn link(path: &Path) -> Option<PathBuf> {
    let meta = fs::symlink_metadata(path).ok()?;
    meta.file_type().is_symlink().then(|| real(path))
}

#[cfg(test)]
mod tests;
