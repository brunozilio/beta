use crate::notes;
use runtime::fold;
use sdk::{Definition, Entry, Event, Journal};

const RETRIES: usize = 3;

pub(crate) fn last(entries: &[Entry]) -> u64 {
    entries.last().map_or(0, |entry| entry.seq)
}

pub(crate) fn stamp(events: Vec<Event>, last: u64, at: i64) -> Vec<Entry> {
    let numbered = events.into_iter().zip(1u64..);
    numbered
        .map(|(event, offset)| Entry {
            seq: last + offset,
            at,
            event,
        })
        .collect()
}

pub(crate) fn append_first(
    journal: &dyn Journal,
    run: &str,
    last_seq: u64,
    entries: &[Entry],
) -> Result<(), String> {
    let Err(error) = journal.append(run, last_seq, entries) else {
        return Ok(());
    };
    let now = journal.read(run)?;
    if last(&now) != last_seq {
        return Err(notes::advanced(run));
    }
    Err(error)
}

pub(crate) fn append_late(
    journal: &dyn Journal,
    def: &Definition,
    run: &str,
    last_seq: u64,
    events: &[Event],
    at: i64,
) -> Result<u64, String> {
    let mut expected = last_seq;
    for _ in 0..RETRIES {
        let entries = stamp(events.to_vec(), expected, at);
        let Err(error) = journal.append(run, expected, &entries) else {
            return Ok(last(&entries));
        };
        let mut now = journal.read(run)?;
        let end = last(&now);
        if end == expected {
            return Err(error);
        }
        now.extend(stamp(events.to_vec(), end, at));
        fold(def, &now).map_err(|_| notes::advanced(run))?;
        expected = end;
    }
    Err(notes::advanced(run))
}

#[cfg(test)]
mod tests;
