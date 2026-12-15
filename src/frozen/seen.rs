use encoding::sha256::sha256_hex;
use sdk::ports::Files;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

const MOST: usize = 2_000;

type Mark = Option<String>;

#[derive(Default)]
struct State {
    before: HashMap<String, HashMap<String, Mark>>,
    damaged: HashMap<String, Mark>,
    mending: HashSet<String>,
    awaited: HashSet<String>,
    asked: HashMap<String, Vec<String>>,
}

impl State {
    fn settle(&mut self, path: &str, now: &Mark) {
        self.damaged.remove(path);
        for marks in self.before.values_mut() {
            if let Some(was) = marks.get_mut(path) {
                *was = now.clone();
            }
        }
    }

    fn differs(&self, paths: &[String]) -> bool {
        paths.iter().all(|path| self.damaged.contains_key(path))
    }
}

#[derive(Default)]
pub struct Seen(Mutex<State>);

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Found {
    pub changed: Vec<String>,
    pub restored: Vec<String>,
    pub fresh: Vec<String>,
}

fn mark(files: &dyn Files, path: &str) -> Mark {
    let text = files.read(path).ok()?;
    Some(sha256_hex(text.as_bytes()))
}

pub fn under(files: &dyn Files, folder: &str, found: &mut Vec<String>) {
    for entry in files.list(folder).unwrap_or_default() {
        match entry.folder {
            _ if found.len() >= MOST => return,
            true => under(files, &entry.path, found),
            false => found.push(entry.path),
        }
    }
}

impl Seen {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn damaged(&self, path: &str) -> bool {
        self.state().damaged.contains_key(path)
    }

    pub fn asks(&self, command: &str) -> bool {
        let state = self.state();
        let asked = state.asked.get(command);
        asked.is_some_and(|paths| state.differs(paths))
    }

    pub fn ask(&self, command: &str, paths: &[String]) {
        let mut state = self.state();
        state.awaited.extend(paths.iter().cloned());
        state.asked.insert(command.to_string(), paths.to_vec());
    }

    pub fn note(&self, files: &dyn Files, thread: &str, paths: &[String], mending: bool) {
        let marks = paths
            .iter()
            .map(|path| (path.clone(), mark(files, path)))
            .collect();
        let mut state = self.state();
        state.before.insert(thread.to_string(), marks);
        if mending {
            state.mending.insert(thread.to_string());
        }
    }

    pub fn compare(&self, files: &dyn Files, thread: &str) -> Found {
        let mut state = self.state();
        let mended = state.mending.remove(thread);
        let mut found = Found::default();
        for (path, was) in state.before.remove(thread).unwrap_or_default() {
            let now = mark(files, &path);
            let awaited = state.awaited.remove(&path);
            match state.damaged.get(&path) {
                Some(frozen) if *frozen == now => {
                    state.settle(&path, &now);
                    found.restored.push(path);
                }
                Some(_) if mended || awaited || now != was => found.changed.push(path),
                None if now != was => {
                    state.damaged.insert(path.clone(), was);
                    found.fresh.push(path.clone());
                    found.changed.push(path);
                }
                _ => {}
            }
        }
        let kept = std::mem::take(&mut state.asked);
        state.asked = kept
            .into_iter()
            .filter(|(_, paths)| state.differs(paths))
            .collect();
        found.fresh.sort();
        found.changed.sort();
        found.restored.sort();
        found
    }
}

#[cfg(test)]
mod tests;
