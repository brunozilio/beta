use crate::workflow::{NOW_MS, held};
use sdk::workflow::ports::Journal;
use sdk::workflow::{Entry, Event};
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Default)]
pub struct MemoryJournal {
    runs: Mutex<BTreeMap<String, Vec<Entry>>>,
    failures: Mutex<Vec<String>>,
    appends: Mutex<Vec<(String, u64, usize)>>,
}

impl MemoryJournal {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn seed(&self, run: &str, events: Vec<Event>) {
        held(&self.runs).insert(run.to_string(), entries(events));
    }

    pub fn fail_next(&self, error: &str) {
        held(&self.failures).push(error.to_string());
    }

    pub fn entries(&self, run: &str) -> Vec<Entry> {
        held(&self.runs).get(run).cloned().unwrap_or_default()
    }

    pub fn events(&self, run: &str) -> Vec<Event> {
        self.entries(run)
            .into_iter()
            .map(|entry| entry.event)
            .collect()
    }

    pub fn runs(&self) -> Vec<String> {
        held(&self.runs).keys().cloned().collect()
    }

    pub fn appends(&self) -> Vec<(String, u64, usize)> {
        held(&self.appends).clone()
    }

    fn failure(&self) -> Option<String> {
        let mut failures = held(&self.failures);
        if failures.is_empty() {
            None
        } else {
            Some(failures.remove(0))
        }
    }
}

impl Journal for MemoryJournal {
    fn read(&self, run: &str) -> Result<Vec<Entry>, String> {
        if let Some(error) = self.failure() {
            return Err(error);
        }
        Ok(self.entries(run))
    }

    fn append(&self, run: &str, expected: u64, added: &[Entry]) -> Result<(), String> {
        if let Some(error) = self.failure() {
            return Err(error);
        }
        let mut runs = held(&self.runs);
        let kept = runs.entry(run.to_string()).or_default();
        let last = kept.last().map_or(0, |entry| entry.seq);
        if last != expected {
            return Err(format!(
                "the journal of {run} ends at {last}, not {expected}; read it again and decide from there"
            ));
        }
        for (offset, entry) in added.iter().enumerate() {
            if entry.seq != expected + offset as u64 + 1 {
                return Err(format!(
                    "entry {} of {run} should be numbered {}",
                    entry.seq,
                    expected + offset as u64 + 1
                ));
            }
        }
        kept.extend_from_slice(added);
        held(&self.appends).push((run.to_string(), expected, added.len()));
        Ok(())
    }
}

pub fn entries(events: Vec<Event>) -> Vec<Entry> {
    let numbered = events.into_iter().enumerate();
    numbered
        .map(|(index, event)| Entry {
            seq: index as u64 + 1,
            at: NOW_MS,
            event,
        })
        .collect()
}
