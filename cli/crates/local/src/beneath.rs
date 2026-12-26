use crate::files::walk;
use rustix::fs::{self, AtFlags, Dir, Mode, OFlags};
use rustix::io::Errno;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

const DEEPEST: usize = 256;

#[derive(Debug)]
pub enum Found {
    File(File),
    Link(PathBuf),
    Nothing,
}

fn linked() -> io::Error {
    io::ErrorKind::NotADirectory.into()
}

fn parted(path: &Path, make: bool) -> io::Result<(OwnedFd, &OsStr)> {
    let nameless = || io::Error::from(io::ErrorKind::InvalidInput);
    let above = path.parent().ok_or_else(nameless)?;
    let name = path.file_name().ok_or_else(nameless)?;
    Ok((walk::real(above, make, linked)?, name))
}

fn away(error: &io::Error) -> bool {
    let kinds = [io::ErrorKind::NotFound, io::ErrorKind::NotADirectory];
    kinds.contains(&error.kind())
}

pub fn found(path: &Path) -> io::Result<Found> {
    let (above, name) = match parted(path, false) {
        Err(error) if away(&error) => return Ok(Found::Nothing),
        parted => parted?,
    };
    if walk::link(&above, name) {
        let lands = fs::readlinkat(&above, name, Vec::new())?;
        let lands = OsString::from_vec(lands.into_bytes());
        return Ok(Found::Link(PathBuf::from(lands)));
    }
    let wanted = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let file = match fs::openat(&above, name, wanted, Mode::empty()) {
        Err(Errno::NOENT | Errno::LOOP | Errno::NXIO | Errno::OPNOTSUPP) => {
            return Ok(Found::Nothing);
        }
        opened => File::from(opened?),
    };
    match file.metadata()?.is_file() {
        true => Ok(Found::File(file)),
        false => Ok(Found::Nothing),
    }
}

pub fn folder(path: &Path) -> io::Result<()> {
    walk::real(path, true, linked).map(drop)
}

pub fn file(path: &Path, runs: bool) -> io::Result<File> {
    let (above, name) = parted(path, true)?;
    let wanted = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL;
    let shared = Mode::RUSR | Mode::WUSR | Mode::RGRP | Mode::ROTH;
    let mode = match runs {
        true => shared | Mode::XUSR | Mode::XGRP | Mode::XOTH,
        false => shared,
    };
    let wanted = wanted | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    Ok(File::from(fs::openat(&above, name, wanted, mode)?))
}

pub fn link(path: &Path, lands: &Path) -> io::Result<()> {
    let (above, name) = parted(path, true)?;
    Ok(fs::symlinkat(lands, &above, name)?)
}

fn names(folder: &OwnedFd) -> io::Result<Vec<OsString>> {
    let mut names = Vec::new();
    for found in Dir::new(walk::listed(folder)?)? {
        let name = OsStr::from_bytes(found?.file_name().to_bytes()).to_os_string();
        if name != "." && name != ".." {
            names.push(name);
        }
    }
    Ok(names)
}

fn swept(above: &OwnedFd, name: &OsStr, depth: usize) -> io::Result<()> {
    let unlinked = fs::unlinkat(above, name, AtFlags::empty());
    if !matches!(unlinked, Err(Errno::ISDIR | Errno::PERM | Errno::ACCESS)) {
        return Ok(unlinked?);
    }
    if depth > DEEPEST {
        return Err(io::Error::other("its folders are too many levels deep"));
    }
    let wanted = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let inside = fs::openat(above, name, wanted, Mode::empty())?;
    for each in names(&inside)? {
        swept(&inside, &each, depth + 1)?;
    }
    Ok(fs::unlinkat(above, name, AtFlags::REMOVEDIR)?)
}

pub fn removed(path: &Path) -> io::Result<()> {
    let done = parted(path, false).and_then(|(above, name)| swept(&above, name, 0));
    match done {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}

#[cfg(test)]
mod tests;
