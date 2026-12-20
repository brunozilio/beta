use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Mutex, MutexGuard, PoisonError};

struct Entry<T> {
    value: T,
    from: Option<IpAddr>,
    until: i64,
}

pub struct Pending<T> {
    entries: Mutex<HashMap<String, Entry<T>>>,
    most: usize,
    each: usize,
}

impl<T> Pending<T> {
    pub fn new(most: usize, each: usize) -> Pending<T> {
        Pending {
            entries: Mutex::new(HashMap::new()),
            most: most.max(1),
            each: each.max(1),
        }
    }

    fn entries(&self) -> MutexGuard<'_, HashMap<String, Entry<T>>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn put(&self, state: String, from: Option<IpAddr>, (value, until): (T, i64), now: i64) {
        let mut entries = self.entries();
        entries.retain(|_, each| each.until > now);
        if from.is_some() {
            let own = entries.values().filter(|each| each.from == from).count();
            if own >= self.each {
                drop_oldest(&mut entries, |each| each.from == from);
            }
        }
        if entries.len() >= self.most {
            drop_oldest(&mut entries, |_| true);
        }
        entries.insert(state, Entry { value, from, until });
    }

    pub fn take(&self, state: &str, now: i64) -> Option<T> {
        let found = self.entries().remove(state)?;
        (found.until > now).then_some(found.value)
    }
}

fn drop_oldest<T>(entries: &mut HashMap<String, Entry<T>>, chosen: impl Fn(&Entry<T>) -> bool) {
    let oldest = entries
        .iter()
        .filter(|(_, each)| chosen(each))
        .min_by_key(|(_, each)| each.until)
        .map(|(state, _)| state.clone());
    if let Some(state) = oldest {
        entries.remove(&state);
    }
}

#[cfg(test)]
mod tests;
