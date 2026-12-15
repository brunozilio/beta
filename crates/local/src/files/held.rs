use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

#[cfg(target_os = "macos")]
const NO_FOLLOW: i32 = 0x0100;
#[cfg(all(
    target_os = "linux",
    any(
        target_arch = "aarch64",
        target_arch = "arm",
        target_arch = "powerpc",
        target_arch = "powerpc64",
        target_arch = "m68k"
    )
))]
const NO_FOLLOW: i32 = 0o100_000;
#[cfg(all(
    target_os = "linux",
    not(any(
        target_arch = "aarch64",
        target_arch = "arm",
        target_arch = "powerpc",
        target_arch = "powerpc64",
        target_arch = "m68k"
    ))
))]
const NO_FOLLOW: i32 = 0o400_000;
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
const NO_FOLLOW: i32 = 0;

const TRIES: usize = 3;

fn moved() -> io::Error {
    io::Error::other(
        "its folder was replaced by a link after the path was checked, so nothing was written; ask again",
    )
}

fn unread() -> io::Error {
    io::Error::other(
        "it or its folder was replaced by a link after the path was checked, so nothing was read; ask again",
    )
}

fn same(file: &File, place: &Path) -> bool {
    let (Ok(there), Ok(held)) = (fs::symlink_metadata(place), file.metadata()) else {
        return false;
    };
    there.dev() == held.dev() && there.ino() == held.ino()
}

fn entered(place: &Path, options: &OpenOptions) -> io::Result<(File, bool)> {
    for _ in 0..TRIES {
        match options.clone().custom_flags(NO_FOLLOW).open(place) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            opened => return opened.map(|file| (file, false)),
        }
        let mut fresh = options.clone();
        match fresh.create_new(true).custom_flags(NO_FOLLOW).open(place) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            made => return made.map(|file| (file, true)),
        }
    }
    Err(io::Error::other(
        "the file kept appearing and vanishing while it was being opened",
    ))
}

fn discard(file: &File, places: &[PathBuf]) {
    for place in places {
        if same(file, place) {
            let _ = fs::remove_file(place);
        }
    }
}

pub fn open(target: &Path, judged: bool, options: &OpenOptions) -> io::Result<File> {
    let Some(name) = target.file_name() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the path names no file",
        ));
    };
    let parent = target
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty());
    let given = parent.unwrap_or(Path::new("."));
    let before = fs::canonicalize(given)?;
    if judged && before != given {
        return Err(moved());
    }
    let place = before.join(name);
    let (file, made) = entered(&place, options)?;
    let after = fs::canonicalize(given).unwrap_or_default();
    if same(&file, &place) && after == before {
        return Ok(file);
    }
    if made {
        discard(&file, &[place, after.join(name)]);
    }
    Err(moved())
}

pub fn read(target: &Path) -> io::Result<File> {
    let (Some(name), Some(given)) = (target.file_name(), target.parent()) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the path names no file",
        ));
    };
    let before = fs::canonicalize(given)?;
    if before != given {
        return Err(unread());
    }
    let place = before.join(name);
    let mut wanted = OpenOptions::new();
    let file = match wanted.read(true).custom_flags(NO_FOLLOW).open(&place) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(error),
        Err(_) if fs::symlink_metadata(&place).is_ok_and(|meta| meta.is_symlink()) => {
            return Err(unread());
        }
        opened => opened?,
    };
    let after = fs::canonicalize(given).unwrap_or_default();
    match same(&file, &place) && after == before {
        true => Ok(file),
        false => Err(unread()),
    }
}

#[cfg(test)]
mod tests;
