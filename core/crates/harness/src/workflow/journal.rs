use crate::workflow::notes;
use runtime::workflow::fold;
use sdk::workflow::{Definition, Entry, Event, Journal};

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

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Appended {
    Done,
    Moved,
}

pub(crate) fn append_first(
    journal: &dyn Journal,
    run: &str,
    last_seq: u64,
    entries: &[Entry],
) -> Result<Appended, String> {
    let Err(error) = journal.append(run, last_seq, entries) else {
        return Ok(Appended::Done);
    };
    let now = journal.read(run)?;
    if last(&now) == last_seq {
        return Err(error);
    }
    let outside = |entry: &Entry| {
        matches!(
            entry.event,
            Event::SignalReceived { .. } | Event::CancelRequested { .. }
        )
    };
    let since = now.iter().filter(|entry| entry.seq > last_seq);
    let only_outside = last(&now) > last_seq && since.clone().all(outside);
    match only_outside {
        true => Ok(Appended::Moved),
        false => Err(notes::advanced(run)),
    }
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
