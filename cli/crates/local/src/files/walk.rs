use rustix::fs::{self, AtFlags, FileType, Mode, OFlags};
use rustix::io::Errno;
use std::ffi::OsStr;
use std::io;
use std::os::fd::OwnedFd;
use std::path::{Component, Path};

#[cfg(any(target_os = "linux", target_os = "android"))]
const PASSED: OFlags = OFlags::PATH;
#[cfg(not(any(target_os = "linux", target_os = "android")))]
const PASSED: OFlags = OFlags::RDONLY;

fn passed() -> OFlags {
    PASSED | OFlags::DIRECTORY | OFlags::CLOEXEC
}

pub fn link(above: &OwnedFd, name: &OsStr) -> bool {
    fs::statat(above, name, AtFlags::SYMLINK_NOFOLLOW)
        .is_ok_and(|found| FileType::from_raw_mode(found.st_mode) == FileType::Symlink)
}

fn inside(above: &OwnedFd, name: &OsStr) -> Result<OwnedFd, Errno> {
    fs::openat(above, name, passed() | OFlags::NOFOLLOW, Mode::empty())
}

fn step(
    above: &OwnedFd,
    name: &OsStr,
    make: bool,
    linked: fn() -> io::Error,
) -> io::Result<OwnedFd> {
    let entered = match inside(above, name) {
        Err(error) if make && error == Errno::NOENT => {
            match fs::mkdirat(above, name, Mode::RWXU | Mode::RWXG | Mode::RWXO) {
                Err(error) if error != Errno::EXIST => return Err(error.into()),
                _ => inside(above, name),
            }
        }
        entered => entered,
    };
    entered.map_err(|error| match link(above, name) {
        true => linked(),
        false => error.into(),
    })
}

pub fn real(folder: &Path, make: bool, linked: fn() -> io::Error) -> io::Result<OwnedFd> {
    let mut parts = folder.components();
    if parts.next() != Some(Component::RootDir) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "a path handed out as real must start at the root; ask for its real path again",
        ));
    }
    let mut held = fs::open("/", passed() | OFlags::NOFOLLOW, Mode::empty())?;
    for part in parts {
        let Component::Normal(name) = part else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "a path handed out as real holds no `..`; ask for its real path again",
            ));
        };
        held = step(&held, name, make, linked)?;
    }
    Ok(held)
}

pub fn listed(held: &OwnedFd) -> io::Result<OwnedFd> {
    let wanted = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
    Ok(fs::openat(held, ".", wanted, Mode::empty())?)
}

pub fn followed(folder: &Path) -> io::Result<OwnedFd> {
    Ok(fs::open(folder, passed(), Mode::empty())?)
}

#[cfg(test)]
mod tests;
