use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

pub const INTERNED_LIMIT: usize = 8 * 1024 * 1024;

const ENTRY: usize = 32;

pub(crate) struct Interned {
    known: BTreeSet<&'static str>,
    held: usize,
}

impl Interned {
    pub(crate) const fn new() -> Interned {
        Interned {
            known: BTreeSet::new(),
            held: 0,
        }
    }

    pub(crate) fn keep(&mut self, text: &str, limit: usize) -> Result<&'static str, String> {
        if let Some(found) = self.known.get(text) {
            return Ok(found);
        }
        let cost = text.len().saturating_add(ENTRY);
        if self.held.saturating_add(cost) > limit {
            return Err(format!(
                "this program keeps at most {limit} bytes of distinct declared names and descriptions and a new one of {} bytes does not fit; declare the same texts from one session to the next, or start the program again",
                text.len()
            ));
        }
        let kept: &'static str = text.to_string().leak();
        self.known.insert(kept);
        self.held = self.held.saturating_add(cost);
        Ok(kept)
    }
}

pub fn interned(text: &str) -> Result<&'static str, String> {
    static KNOWN: Mutex<Interned> = Mutex::new(Interned::new());
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    known.keep(text, INTERNED_LIMIT)
}

#[cfg(test)]
mod tests;
