use crate::board::Board;
use crate::machine::now;
use crate::routes::Told;
use crate::store::write_whole;
use crate::value::{figure, list, object, set, string, text, whole};
use engineer::Engineer;
use json::Value;
use signals::Seen;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

mod engineer;
mod failing;
mod proposing;
mod signals;

pub use engineer::{owns, source};

const KEPT: &str = "findings.json";
const FINDINGS: &str = "findings";
const OPEN: &str = "open";
const SOLVED: &str = "solved";
const EVERY: u64 = 5 * 60 * 1000;
const AWAY: u64 = 2 * EVERY;
const MOST: usize = 300;

pub struct Supervising {
    file: PathBuf,
    at: AtomicU64,
    found: Mutex<Vec<Value>>,
    engineer: Engineer,
}

fn began(seen: &Seen, now: u64) -> Value {
    object(vec![
        ("key", string(seen.key())),
        ("signal", string(seen.signal)),
        ("subject", string(&seen.subject)),
        ("title", string(&seen.title)),
        ("evidence", string(&seen.evidence)),
        ("state", string(OPEN)),
        ("first", figure(now)),
        ("last", figure(now)),
        ("times", figure(1)),
    ])
}

fn again(found: &mut Value, seen: &Seen, now: u64) {
    if text(found, "state") == SOLVED {
        let times = whole(found, "times").unwrap_or(1).unsigned_abs();
        set(found, "times", figure(times + 1));
        set(found, "state", string(OPEN));
    }
    set(found, "title", string(&seen.title));
    set(found, "evidence", string(&seen.evidence));
    set(found, "last", figure(now));
}

fn away(found: &Value, now: u64) -> bool {
    let last = whole(found, "last").unwrap_or(0).unsigned_abs();
    now.saturating_sub(last) >= AWAY
}

fn merged(mut held: Vec<Value>, seen: &[Seen], now: u64) -> Vec<Value> {
    for each in &mut held {
        let key = text(each, "key").to_string();
        match seen.iter().find(|seen| seen.key() == key) {
            Some(seen) => again(each, seen, now),
            None if away(each, now) => set(each, "state", string(SOLVED)),
            None => {}
        }
    }
    let fresh = |seen: &&Seen| !held.iter().any(|each| text(each, "key") == seen.key());
    let fresh: Vec<Value> = seen
        .iter()
        .filter(fresh)
        .map(|one| began(one, now))
        .collect();
    held.extend(fresh);
    held.sort_by_key(|each| {
        let last = whole(each, "last").unwrap_or(0);
        (text(each, "state") != OPEN, std::cmp::Reverse(last))
    });
    held.truncate(MOST);
    held
}

impl Supervising {
    pub fn open(data: &Path) -> Supervising {
        let file = data.join(KEPT);
        let read = std::fs::read_to_string(&file).unwrap_or_default();
        let kept = json::parse(&read).unwrap_or(Value::Null);
        Supervising {
            file,
            at: AtomicU64::new(0),
            found: Mutex::new(list(&kept, FINDINGS).to_vec()),
            engineer: Engineer::open(data, now()),
        }
    }

    fn found(&self) -> MutexGuard<'_, Vec<Value>> {
        self.found.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn value(&self) -> Value {
        object(vec![(FINDINGS, Value::Array(self.found().clone()))])
    }
}

impl Board {
    pub(crate) fn supervises(&self) {
        let (own, now) = (&self.supervising, now());
        self.engineers(now);
        if now.saturating_sub(own.at.load(Ordering::SeqCst)) < EVERY {
            return;
        }
        own.at.store(now, Ordering::SeqCst);
        self.looks_over(now);
    }

    fn looks_over(&self, now: u64) {
        let low = self.flow.lanes.full();
        let seen = self
            .flow
            .store
            .look(|cards| signals::all(cards, (now, low)));
        let own = &self.supervising;
        {
            let mut found = own.found();
            *found = merged(std::mem::take(&mut *found), &seen, now);
        }
        self.proposes(&seen, now);
        let _ = write_whole(&own.file, &own.value().to_json());
    }

    pub(crate) fn findings(&self) -> Told {
        Ok(self.supervising.value())
    }
}

#[cfg(test)]
mod tests;
