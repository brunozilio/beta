use super::checked::Capture;
use crate::images;
use sdk::ports::Random;
use std::fs;
use std::path::Path;

const LARGEST: u64 = 25 * 1024 * 1024;

pub struct Shelf<'a> {
    pub root: &'a Path,
    pub data: &'a Path,
    pub id: &'a str,
    pub random: &'a dyn Random,
}

pub(crate) fn held(root: &Path, file: &str) -> Result<Vec<u8>, String> {
    let away = || format!("{file} is not a capture inside the task's folder");
    let root = root.canonicalize().map_err(|_| away())?;
    let found = root.join(file).canonicalize().map_err(|_| away())?;
    if !found.starts_with(&root) || !found.is_file() {
        return Err(away());
    }
    if fs::metadata(&found).map_or(0, |meta| meta.len()) > LARGEST {
        return Err(format!("{file} is over 25 MB"));
    }
    fs::read(&found).map_err(|why| format!("could not read {file}: {why}"))
}

fn taken(root: &Path, file: &str) -> Result<Vec<u8>, String> {
    let bytes = held(root, file)?;
    images::capture(bytes).map_err(|why| format!("{file}: {why}"))
}

fn kept(shelf: &Shelf, side: Option<&String>, notes: &mut Vec<String>) -> Option<String> {
    let file = side?;
    let bytes = taken(shelf.root, file);
    let named =
        bytes.and_then(|bytes| images::keep((shelf.data, shelf.id), shelf.random, &[bytes]));
    match named.map(|mut names| names.pop()) {
        Ok(name) => name,
        Err(why) => {
            notes.push(format!("A capture was left out of the review map: {why}"));
            None
        }
    }
}

pub fn shelved(shelf: &Shelf, captures: &[Capture], notes: &mut Vec<String>) -> Vec<Capture> {
    let each = |capture: &Capture| {
        let before = kept(shelf, capture.before.as_ref(), notes);
        let after = kept(shelf, capture.after.as_ref(), notes);
        (before.is_some() || after.is_some()).then(|| Capture {
            before,
            after,
            caption: capture.caption.clone(),
        })
    };
    captures.iter().filter_map(each).collect()
}
