use local::beneath::{self, Found};
use std::io::{self, Read};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

const LARGEST: u64 = 300 * 1024 * 1024;
const RUNS: u32 = 0o100;

#[derive(Default)]
pub struct Skips<'a>(pub Vec<&'a str>);

fn failed(name: &Path, error: &io::Error) -> String {
    format!("cannot copy {} to the prototype: {error}", name.display())
}

fn one((from, to): (&Path, &Path), left: &mut u64) -> io::Result<()> {
    let file = match beneath::found(from)? {
        Found::Nothing => return Ok(()),
        Found::Link(lands) => return beneath::link(to, &lands),
        Found::File(file) => file,
    };
    let runs = file.metadata()?.permissions().mode() & RUNS != 0;
    let mut into = beneath::file(to, runs)?;
    let size = io::copy(&mut file.take(*left + 1), &mut into)?;
    *left = left.checked_sub(size).ok_or_else(|| {
        io::Error::other(format!(
            "the project has more than {} MB of files, too many for a prototype",
            LARGEST / 1024 / 1024
        ))
    })?;
    Ok(())
}

pub fn copied(names: &[String], (from, into): (&Path, &Path), skips: &Skips) -> Result<(), String> {
    beneath::folder(into).map_err(|error| failed(into, &error))?;
    let mut left = LARGEST;
    for name in names {
        if name.split('/').any(|part| skips.0.contains(&part)) {
            continue;
        }
        match one((&from.join(name), &into.join(name)), &mut left) {
            Err(error) if error.kind() == io::ErrorKind::NotADirectory => {}
            done => done.map_err(|error| failed(Path::new(name), &error))?,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
