use super::line::Session;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

const EXTENSION: &str = "usage";
const FILES: usize = 20_000;
const MOST: u64 = 256 * 1024 * 1024;

#[derive(Default)]
struct Taken {
    upto: u64,
    session: Session,
}

#[derive(Default)]
pub struct Held {
    kept: HashMap<String, Taken>,
    whole: bool,
}

impl Held {
    pub fn all(&self) -> impl Iterator<Item = (&str, &Session)> {
        self.kept
            .iter()
            .map(|(id, read)| (id.as_str(), &read.session))
    }

    pub fn has(&self, id: &str) -> bool {
        self.kept.contains_key(id)
    }

    pub fn whole(&self) -> bool {
        self.whole
    }
}

pub struct Shelf {
    most: u64,
    held: Mutex<Held>,
}

impl Default for Shelf {
    fn default() -> Shelf {
        Shelf::of(MOST)
    }
}

struct Found {
    id: String,
    path: PathBuf,
    size: u64,
}

fn found(folder: &Path) -> Vec<Found> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let each = entries.filter_map(Result::ok).filter_map(|entry| {
        let path = entry.path();
        let named = path.extension().is_some_and(|name| name == EXTENSION);
        let id = path.file_stem()?.to_str()?.to_string();
        let about = entry.metadata().ok()?;
        (named && about.is_file()).then_some(Found {
            id,
            size: about.len(),
            path,
        })
    });
    let mut all: Vec<Found> = each.collect();
    all.sort_by(|one, other| other.id.cmp(&one.id));
    all
}

impl Taken {
    fn read(&mut self, path: &Path) -> Result<(), std::io::Error> {
        let mut file = File::open(path)?;
        file.seek(SeekFrom::Start(self.upto))?;
        let mut bytes = Vec::new();
        file.take(MOST).read_to_end(&mut bytes)?;
        let end = bytes.iter().rposition(|byte| *byte == b'\n');
        let ended = &bytes[..end.map_or(0, |at| at + 1)];
        for line in String::from_utf8_lossy(ended).lines() {
            self.session.take(line);
        }
        self.upto += ended.len() as u64;
        Ok(())
    }
}

impl Shelf {
    pub fn of(most: u64) -> Shelf {
        Shelf {
            most,
            held: Mutex::default(),
        }
    }

    pub fn read<T>(&self, folder: &Path, work: impl FnOnce(&Held) -> T) -> T {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        self.refresh(&mut held, folder);
        work(&held)
    }

    fn refresh(&self, held: &mut Held, folder: &Path) {
        let mut all = found(folder);
        held.whole = all.len() <= FILES;
        all.truncate(FILES);
        let mut before = std::mem::take(&mut held.kept);
        let mut left = self.most;
        for each in all {
            let mut read = before.remove(&each.id).unwrap_or_default();
            if each.size < read.upto {
                read = Taken::default();
            }
            let more = each.size - read.upto;
            if more > left {
                held.whole = false;
            } else if more > 0 && read.read(&each.path).is_ok() {
                left -= more;
            }
            if read.upto > 0 {
                held.kept.insert(each.id, read);
            }
        }
    }
}

#[cfg(test)]
mod tests;
