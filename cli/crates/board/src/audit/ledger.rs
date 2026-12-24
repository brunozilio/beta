use super::filter::Filter;
use super::view::entry;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Error, Seek, SeekFrom};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

const MOST: u64 = 256 * 1024 * 1024;
const NEWLINE: u8 = b'\n';

pub struct Line {
    pub start: u64,
    pub at: i64,
    pub who: u32,
    pub did: u32,
    pub via: u32,
    pub outcome: u32,
    pub own: bool,
    pub agent: bool,
}

#[derive(Default)]
pub struct Names {
    ids: HashMap<String, u32>,
    all: Vec<String>,
}

impl Names {
    fn kept(&mut self, name: String) -> u32 {
        if let Some(id) = self.ids.get(&name) {
            return *id;
        }
        let id = u32::try_from(self.all.len()).unwrap_or(u32::MAX);
        self.all.push(name.clone());
        self.ids.insert(name, id);
        id
    }

    pub fn wanted(&self, name: &str) -> Option<u32> {
        match name.is_empty() {
            true => None,
            false => Some(self.ids.get(name).copied().unwrap_or(u32::MAX)),
        }
    }

    pub fn of(&self, id: u32) -> &str {
        self.all.get(id as usize).map_or("", String::as_str)
    }
}

#[derive(Default)]
struct Searched {
    words: String,
    held: Vec<bool>,
}

#[derive(Default)]
pub struct Kept {
    pub from: u64,
    end: u64,
    pub names: Names,
    pub people: HashMap<u32, String>,
    pub lines: Vec<Line>,
    searched: Searched,
}

fn walked(file: &Path, from: u64, mut each: impl FnMut(u64, &[u8])) -> Result<u64, Error> {
    let mut open = File::open(file)?;
    open.seek(SeekFrom::Start(from))?;
    let mut reader = BufReader::with_capacity(512 * 1024, open);
    let mut at = from;
    let mut line = Vec::new();
    loop {
        line.clear();
        let read = reader.read_until(NEWLINE, &mut line)?;
        if line.last() != Some(&NEWLINE) {
            return Ok(at);
        }
        each(at, &line);
        at += read as u64;
    }
}

fn read(line: &[u8]) -> Option<super::view::Entry> {
    entry(json::parse(&String::from_utf8_lossy(line)).ok()?)
}

impl Kept {
    fn take(&mut self, start: u64, line: &[u8]) {
        let Some(found) = read(line) else {
            return;
        };
        let (own, agent) = (found.own(), found.agent());
        let who = self.names.kept(found.who);
        self.people.insert(who, found.name);
        self.lines.push(Line {
            start,
            at: found.at,
            who,
            did: self.names.kept(found.did),
            via: self.names.kept(found.via),
            outcome: self.names.kept(found.outcome.to_string()),
            own,
            agent,
        });
    }

    fn follow(&mut self, file: &Path, most: u64) -> Result<(), Error> {
        let size = file.metadata()?.len();
        if size < self.end {
            *self = Kept::default();
        }
        let mut from = self.end;
        if from == 0 && size > most {
            from = size - most;
            self.from = from;
        }
        let mut broken = from > 0 && self.end == 0;
        self.end = walked(file, from, |start, line| {
            match std::mem::take(&mut broken) {
                true => self.from = start + line.len() as u64,
                false => self.take(start, line),
            }
        })?;
        Ok(())
    }

    fn search(&mut self, file: &Path, words: &str) -> Result<(), Error> {
        if self.searched.words != words {
            self.searched = Searched {
                words: words.to_string(),
                held: Vec::new(),
            };
        }
        let next = self.searched.held.len();
        let Some(first) = self.lines.get(next).filter(|_| !words.is_empty()) else {
            return Ok(());
        };
        let (lines, held) = (&self.lines, &mut self.searched.held);
        walked(file, first.start, |start, line| {
            if lines
                .get(held.len())
                .is_some_and(|each| each.start == start)
            {
                held.push(read(line).is_some_and(|found| found.searched(words)));
            }
        })?;
        Ok(())
    }

    pub fn said(&self, at: usize) -> bool {
        self.searched.words.is_empty() || self.searched.held.get(at).copied().unwrap_or(false)
    }

    pub fn whole(&self) -> bool {
        self.from == 0
    }

    pub fn before(&self, before: Option<u64>) -> usize {
        let before = before.unwrap_or(u64::MAX);
        self.lines.partition_point(|line| line.start < before)
    }
}

pub struct Ledger {
    kept: Mutex<Kept>,
    most: u64,
}

impl Default for Ledger {
    fn default() -> Ledger {
        Ledger::of(MOST)
    }
}

impl Ledger {
    pub fn of(most: u64) -> Ledger {
        Ledger {
            kept: Mutex::default(),
            most,
        }
    }

    pub fn read<T>(
        &self,
        file: &Path,
        filter: &Filter,
        work: impl FnOnce(&Kept) -> T,
    ) -> Result<T, String> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if file.exists() {
            let followed = kept.follow(file, self.most);
            let read = followed.and_then(|()| kept.search(file, &filter.words));
            read.map_err(|error| format!("cannot read the audit: {error}"))?;
        }
        Ok(work(&kept))
    }
}

#[cfg(test)]
mod tests;
