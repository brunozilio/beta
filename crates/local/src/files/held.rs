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

fn folder(target: &Path) -> io::Result<PathBuf> {
    let parent = target
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty());
    fs::canonicalize(parent.unwrap_or(Path::new(".")))
}

pub fn open(target: &Path, options: &mut OpenOptions) -> io::Result<File> {
    let Some(name) = target.file_name() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the path names no file",
        ));
    };
    let place = folder(target)?.join(name);
    let file = options.custom_flags(NO_FOLLOW).open(&place)?;
    let (there, held) = (fs::symlink_metadata(&place)?, file.metadata()?);
    let same = there.dev() == held.dev() && there.ino() == held.ino();
    if same && folder(target)?.join(name) == place {
        Ok(file)
    } else {
        Err(io::Error::other(
            "the path was pointed somewhere else while it was being opened, so nothing was written",
        ))
    }
}

#[cfg(test)]
mod tests;
