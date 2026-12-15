use super::walk;
use rustix::fs::{self, AtFlags, Mode, OFlags};
use std::ffi::OsStr;
use std::fs::File;
use std::io;
use std::os::fd::OwnedFd;
use std::path::Path;

fn moved() -> io::Error {
    io::Error::other(
        "its folder was replaced by a link after the path was checked, so nothing was written; ask again",
    )
}

fn private() -> Mode {
    Mode::RUSR | Mode::WUSR
}

fn shared() -> Mode {
    private() | Mode::RGRP | Mode::WGRP | Mode::ROTH | Mode::WOTH
}

fn unread() -> io::Error {
    io::Error::other(
        "it or its folder was replaced by a link after the path was checked, so nothing was read; ask again",
    )
}

pub struct Parent(OwnedFd);

impl Parent {
    fn open(&self, name: &OsStr, wanted: OFlags, mode: Mode) -> io::Result<File> {
        let flags = wanted | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let file = fs::openat(&self.0, name, flags, mode)?;
        Ok(File::from(file))
    }

    pub fn fresh(&self, name: &OsStr) -> io::Result<File> {
        let wanted = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL;
        self.open(name, wanted, private())
    }

    pub fn rename(&self, from: &OsStr, to: &OsStr) -> io::Result<()> {
        Ok(fs::renameat(&self.0, from, &self.0, to)?)
    }

    pub fn discard(&self, name: &OsStr) {
        let _ = fs::unlinkat(&self.0, name, AtFlags::empty());
    }
}

pub fn parent(target: &Path, judged: bool) -> io::Result<(Parent, &OsStr)> {
    within(target, judged, moved)
}

fn within(target: &Path, judged: bool, linked: fn() -> io::Error) -> io::Result<(Parent, &OsStr)> {
    let Some(name) = target.file_name() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the path names no file",
        ));
    };
    let given = target
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty());
    let given = given.unwrap_or(Path::new("."));
    let folder = match judged {
        true => walk::real(given, false, linked)?,
        false => walk::followed(given)?,
    };
    Ok((Parent(folder), name))
}

pub fn write(target: &Path, judged: bool) -> io::Result<File> {
    let (folder, name) = parent(target, judged)?;
    folder.open(name, OFlags::WRONLY | OFlags::CREATE, shared())
}

pub fn append(target: &Path, judged: bool) -> io::Result<File> {
    let (folder, name) = parent(target, judged)?;
    let wanted = OFlags::RDWR | OFlags::APPEND | OFlags::CREATE;
    folder.open(name, wanted, shared())
}

pub fn read(target: &Path) -> io::Result<File> {
    let (folder, name) = within(target, true, unread)?;
    match folder.open(name, OFlags::RDONLY, Mode::empty()) {
        Err(_) if walk::link(&folder.0, name) => Err(unread()),
        opened => opened,
    }
}

#[cfg(test)]
mod tests;
