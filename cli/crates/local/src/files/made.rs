use super::walk;
use std::fs;
use std::io;
use std::path::Path;

fn linked() -> io::Error {
    io::Error::other(
        "a folder on its way was replaced by a link after the path was checked, so nothing was written; ask again",
    )
}

pub fn folders(parent: &Path, judged: bool) -> io::Result<()> {
    match judged {
        true => walk::real(parent, true, linked).map(drop),
        false => fs::create_dir_all(parent),
    }
}

#[cfg(test)]
mod tests;
