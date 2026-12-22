use crate::card::Card;
use crate::concluding::publishable;
use crate::store::{private_folder, write_whole};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use toolbox::tasks::{FOLDER, REVIEWED};

#[derive(Default)]
pub struct Marks {
    folder: PathBuf,
    known: HashMap<String, bool>,
}

impl Marks {
    pub fn new(folder: &Path) -> Marks {
        Marks {
            folder: folder.to_path_buf(),
            known: HashMap::new(),
        }
    }

    fn named(&self, card: &Card) -> Option<String> {
        let place = Path::new(card.text("worktree"));
        let own = place.parent() == Some(&self.folder.join(FOLDER));
        let name = place.file_name().filter(|_| own)?;
        Some(name.to_string_lossy().into_owned())
    }

    fn put(&mut self, name: String, free: bool) {
        if self.known.get(&name) == Some(&free) {
            return;
        }
        let folder = self.folder.join(REVIEWED);
        let mark = folder.join(&name);
        let done = match free {
            true => private_folder(&folder)
                .and_then(|()| write_whole(&mark, ""))
                .is_ok(),
            false => fs::remove_file(&mark).is_ok() || !mark.exists(),
        };
        if done {
            self.known.insert(name, free);
        }
    }

    pub fn keep(&mut self, card: &Card) {
        if let Some(name) = self.named(card) {
            self.put(name, publishable(card));
        }
    }

    pub fn drop(&mut self, card: &Card) {
        if let Some(name) = self.named(card) {
            self.put(name.clone(), false);
            self.known.remove(&name);
        }
    }
}

#[cfg(test)]
mod tests;
