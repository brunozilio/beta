use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path};

const NO_FOLLOW: i32 = if cfg!(target_os = "macos") {
    0x100
} else if cfg!(target_arch = "aarch64") {
    0x8000
} else {
    0x20000
};
const NO_WAIT: i32 = if cfg!(target_os = "macos") {
    0x4
} else {
    0x800
};

fn stands(root: &Path, name: &Path, opened: &Metadata) -> bool {
    let mut at = root.to_path_buf();
    let mut last = None;
    for part in name.components() {
        at.push(part);
        let Ok(found) = fs::symlink_metadata(&at) else {
            return false;
        };
        if found.file_type().is_symlink() {
            return false;
        }
        last = Some(found);
    }
    last.is_some_and(|found| (found.dev(), found.ino()) == (opened.dev(), opened.ino()))
}

fn opened(root: &Path, name: &Path) -> Option<File> {
    let root = root.canonicalize().ok()?;
    let plain = |part: Component| matches!(part, Component::Normal(_));
    if name.as_os_str().is_empty() || !name.components().all(plain) {
        return None;
    }
    let mut options = OpenOptions::new();
    let options = options.read(true).custom_flags(NO_FOLLOW | NO_WAIT);
    let file = options.open(root.join(name)).ok()?;
    let found = file.metadata().ok()?;
    (found.is_file() && stands(&root, name, &found)).then_some(file)
}

pub fn read(root: &Path, name: &Path, most: u64) -> io::Result<Option<Vec<u8>>> {
    let file = opened(root, name).ok_or(io::ErrorKind::NotFound)?;
    let mut bytes = Vec::new();
    file.take(most + 1).read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= most).then_some(bytes))
}

#[cfg(test)]
mod tests;
