use super::{Listed, Meta};
use crate::relay::keep;
use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Kept {
    pub generation: String,
    pub brought: bool,
    pub files: Listed,
}

pub struct Shelf {
    file: PathBuf,
    _alone: File,
}

fn read(line: &str) -> Option<(String, Meta)> {
    let (meta, name) = line.split_once('|')?;
    let mut parts = meta.split(' ');
    let meta = Meta {
        mode: parts.next()?.parse().ok()?,
        size: parts.next()?.parse().ok()?,
        at: parts.next()?.parse().ok()?,
    };
    Some((name.to_string(), meta))
}

impl Kept {
    fn parsed(text: &str) -> Option<Kept> {
        let mut lines = text.lines();
        let (generation, brought) = lines.next()?.split_once(' ')?;
        Some(Kept {
            generation: generation.to_string(),
            brought: brought == "1",
            files: lines.filter_map(read).collect(),
        })
    }

    fn text(&self) -> String {
        let brought = u8::from(self.brought);
        let mut text = format!("{} {brought}\n", self.generation);
        for (name, Meta { mode, size, at }) in &self.files {
            text.push_str(&format!("{mode} {size} {at}|{name}\n"));
        }
        text
    }
}

impl Shelf {
    pub fn open(file: &Path) -> Result<Shelf, String> {
        let failed = |error| format!("cannot open {}: {error}", file.display());
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder).map_err(failed)?;
        }
        let mut options = OpenOptions::new();
        let alone = options.create(true).truncate(false).write(true);
        let alone = alone.open(file.with_extension("lock")).map_err(failed)?;
        alone.lock().map_err(failed)?;
        Ok(Shelf {
            file: file.to_path_buf(),
            _alone: alone,
        })
    }

    pub fn read(&self) -> Kept {
        let text = fs::read_to_string(&self.file).unwrap_or_default();
        Kept::parsed(&text).unwrap_or_default()
    }

    pub fn write(&self, kept: &Kept) -> Result<(), String> {
        keep(&self.file, &kept.text())
            .map_err(|error| format!("cannot keep {}: {error}", self.file.display()))
    }

    pub fn forget(&self) {
        let _ = fs::remove_file(&self.file);
    }
}

#[cfg(test)]
mod tests;
