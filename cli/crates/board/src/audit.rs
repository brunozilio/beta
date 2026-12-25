mod filter;
mod ledger;
mod tally;
mod view;

pub use filter::{Filter, instant as timed, listed};
pub use ledger::Ledger;
pub use tally::{Spans, counts};

use crate::board::Board;
use crate::people::Person;
use crate::routes::{Call, Told, refuse};
use crate::value::{figure, object};
use crate::web::asked;
use json::Value;
use ledger::Kept;
use std::fs::File;
use std::io::{BufRead, BufReader, Error, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use tally::Wanted;
use view::{Entry, entry};

const PAGE: usize = 100;
const CHUNK: u64 = 512 * 1024;
const CHUNKS: usize = 32;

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

struct Chosen {
    starts: Vec<u64>,
    rest: Option<u64>,
}

fn chosen(kept: &Kept, before: Option<u64>, filter: &Filter) -> Chosen {
    let wanted = Wanted::new(filter, kept);
    let older = (0..kept.before(before)).rev();
    let mut found = older.filter(|at| kept.said(*at) && wanted.holds(&kept.lines[*at]));
    let starts: Vec<u64> = (&mut found)
        .take(PAGE)
        .map(|at| kept.lines[at].start)
        .collect();
    let more = found.next().and(starts.last().copied());
    let rest = more.or((!kept.whole()).then_some(kept.from));
    Chosen { starts, rest }
}

fn at(file: &Path, starts: &[u64]) -> Result<Vec<Value>, Error> {
    let mut open = BufReader::new(File::open(file)?);
    let mut lines = Vec::with_capacity(starts.len());
    for start in starts {
        let mut line = Vec::new();
        open.seek(SeekFrom::Start(*start))?;
        open.read_until(b'\n', &mut line)?;
        lines.extend(parsed(&line).map(Entry::value));
    }
    Ok(lines)
}

pub fn page(
    ledger: &Ledger,
    file: &Path,
    (before, filter): (Option<u64>, &Filter),
) -> Result<Value, String> {
    let failed = |error: Error| format!("cannot read the audit: {error}");
    let found = ledger.read(file, filter, |kept| chosen(kept, before, filter))?;
    let (lines, rest) = match (found.starts.is_empty(), found.rest) {
        (true, None) => (Vec::new(), 0),
        (true, Some(from)) => {
            let before = before.map_or(from, |before| before.min(from));
            read(file, Some(before), filter).map_err(failed)?
        }
        (false, rest) => (
            at(file, &found.starts).map_err(failed)?,
            rest.unwrap_or_default(),
        ),
    };
    let next = if rest == 0 { Value::Null } else { figure(rest) };
    Ok(object(vec![("lines", Value::Array(lines)), ("next", next)]))
}

fn path(home: &Path) -> PathBuf {
    home.join("logs").join("audit.jsonl")
}

pub fn recorded(home: &Path, did: &str, (task, pull): (&str, &str)) -> bool {
    let filter = Filter {
        words: pull.to_lowercase(),
        who: Person::server().id,
        did: did.to_string(),
        ..Filter::default()
    };
    let (lines, _) = read(&path(home), None, &filter).unwrap_or_default();
    let mut found = lines
        .iter()
        .filter_map(|line| entry(line.get("record")?.clone()));
    let about = |found: &Entry| found.links.contains(&("task", task.to_string()));
    !pull.is_empty() && found.any(|found| about(&found) && found.field("pull") == pull)
}

impl Board {
    pub(crate) fn audited(&self, call: &Call) -> Told {
        let file = path(&self.flow.delivery.home);
        let filter = Filter::asked(call.query).map_err(|why| refuse(400, &why))?;
        if asked(call.query, "counts").is_some() {
            let spans = Spans::asked(call.query).map_err(|why| refuse(400, &why))?;
            return Ok(counts(&self.ledger, &file, (&filter, &spans))?);
        }
        let before = asked(call.query, "before").and_then(|at| at.parse().ok());
        Ok(page(&self.ledger, &file, (before, &filter))?)
    }
}

#[cfg(test)]
mod tests;
