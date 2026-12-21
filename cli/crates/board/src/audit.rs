mod filter;
mod view;

pub use filter::Filter;

use crate::value::{figure, object, string};
use json::Value;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Error, Read, Seek, SeekFrom};
use std::path::Path;
use view::{Entry, entry};

const PAGE: usize = 100;
const CHUNK: u64 = 512 * 1024;
const CHUNKS: usize = 32;
const LISTED: usize = 200;

fn chunk(file: &mut File, from: u64, to: u64) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(from))?;
    file.take(to - from).read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn parsed(bytes: &[u8]) -> Option<Entry> {
    entry(json::parse(&String::from_utf8_lossy(bytes)).ok()?)
}

fn taken(bytes: &[u8], (from, filter): (u64, &Filter), lines: &mut Vec<Value>) -> u64 {
    let mut end = bytes.len();
    while end > 0 && lines.len() < PAGE {
        let body = &bytes[..end - usize::from(bytes[end - 1] == b'\n')];
        let start = body.iter().rposition(|byte| *byte == b'\n');
        if start.is_none() && from > 0 {
            let endless = end == bytes.len();
            return if endless { from } else { from + end as u64 };
        }
        let start = start.map_or(0, |at| at + 1);
        let found = parsed(&body[start..]).filter(|found| filter.holds(found));
        lines.extend(found.map(Entry::value));
        end = start;
    }
    from + end as u64
}

fn read(file: &Path, before: Option<u64>, filter: &Filter) -> Result<(Vec<Value>, u64), Error> {
    let mut open = File::open(file)?;
    let size = open.metadata()?.len();
    let mut end = before.map_or(size, |before| before.min(size));
    let mut lines = Vec::new();
    for _ in 0..CHUNKS {
        if end == 0 || lines.len() == PAGE {
            break;
        }
        let from = end.saturating_sub(CHUNK);
        let bytes = chunk(&mut open, from, end)?;
        end = taken(&bytes, (from, filter), &mut lines);
    }
    Ok((lines, end))
}

pub fn page(file: &Path, before: Option<u64>, filter: &Filter) -> Result<Value, String> {
    let (lines, end) = match file.exists() {
        true => {
            read(file, before, filter).map_err(|error| format!("cannot read the audit: {error}"))?
        }
        false => (Vec::new(), 0),
    };
    let next = if end == 0 { Value::Null } else { figure(end) };
    Ok(object(vec![("lines", Value::Array(lines)), ("next", next)]))
}

fn newest(file: &Path) -> Result<Vec<Entry>, Error> {
    let mut open = File::open(file)?;
    let size = open.metadata()?.len();
    let from = size.saturating_sub(CHUNK * CHUNKS as u64);
    let bytes = chunk(&mut open, from, size)?;
    let mut lines = bytes.split(|byte| *byte == b'\n');
    if from > 0 {
        lines.next();
    }
    Ok(lines.filter_map(parsed).collect())
}

fn listed(seen: BTreeMap<String, String>) -> Value {
    let each =
        |(id, name): (String, String)| object(vec![("id", string(id)), ("name", string(name))]);
    Value::Array(seen.into_iter().take(LISTED).map(each).collect())
}

pub fn facets(file: &Path) -> Result<Value, String> {
    let entries = match file.exists() {
        true => newest(file).map_err(|error| format!("cannot read the audit: {error}"))?,
        false => Vec::new(),
    };
    let (mut people, mut actions, mut ways) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    for entry in entries {
        if !entry.who.is_empty() {
            people.entry(entry.who).or_insert(entry.name);
        }
        actions.entry(entry.did.clone()).or_insert(entry.did);
        if !entry.via.is_empty() {
            ways.entry(entry.via.clone()).or_insert(entry.via);
        }
    }
    actions.remove("");
    Ok(object(vec![
        ("people", listed(people)),
        ("actions", listed(actions)),
        ("ways", listed(ways)),
    ]))
}

#[cfg(test)]
mod tests;
