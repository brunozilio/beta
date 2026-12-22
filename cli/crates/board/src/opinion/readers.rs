use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const LONGEST: Duration = Duration::from_secs(20 * 60);

struct Live {
    opinion: String,
    pid: u32,
    until: Instant,
}

#[derive(Default)]
pub struct Readers {
    live: Mutex<HashMap<String, Live>>,
    closing: AtomicBool,
}

pub type Reading = (String, String, u32);

impl Readers {
    fn live(&self) -> MutexGuard<'_, HashMap<String, Live>> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn began(&self, id: &str, opinion: &str, pid: u32) -> bool {
        let live = Live {
            opinion: opinion.to_string(),
            pid,
            until: Instant::now() + LONGEST,
        };
        self.live().insert(id.to_string(), live);
        !self.closing.load(Ordering::SeqCst)
    }

    pub fn ended(&self, id: &str, opinion: &str) {
        self.live()
            .retain(|each, live| each != id || live.opinion != opinion);
    }

    pub fn of(&self, id: &str) -> Option<u32> {
        self.live().get(id).map(|live| live.pid)
    }

    fn taken(&self, due: impl Fn(&Live) -> bool) -> Vec<Reading> {
        let mut live = self.live();
        let found = live.extract_if(|_, live| due(live));
        found
            .map(|(id, live)| (id, live.opinion, live.pid))
            .collect()
    }

    pub fn late(&self) -> Vec<Reading> {
        let now = Instant::now();
        self.taken(|live| live.until <= now)
    }

    pub fn closing(&self) -> bool {
        self.closing.load(Ordering::SeqCst)
    }

    pub fn close(&self) -> Vec<Reading> {
        self.closing.store(true, Ordering::SeqCst);
        self.taken(|_| true)
    }
}

pub fn ordered(models: Vec<String>, current: &str, chosen: &str) -> Vec<String> {
    let provider = |model: &str| model.split(':').next().unwrap_or("").to_string();
    let same = provider(current);
    let mut found: Vec<String> = models.into_iter().filter(|each| each != current).collect();
    found.sort_by_key(|each| (provider(each) == same, each != chosen));
    found
}

#[cfg(test)]
mod tests;
