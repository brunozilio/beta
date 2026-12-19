use std::collections::BTreeMap;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

#[derive(Default)]
pub struct Carrying {
    runs: Mutex<BTreeMap<String, Carried>>,
    freed: Condvar,
}

#[derive(Default)]
struct Carried {
    poked: bool,
    cancelled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Claim {
    Taken,
    Poked,
}

impl Carrying {
    pub fn new() -> Self {
        Self::default()
    }

    fn held(&self) -> MutexGuard<'_, BTreeMap<String, Carried>> {
        self.runs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn claim(&self, run: &str) -> bool {
        let mut runs = self.held();
        if runs.contains_key(run) {
            return false;
        }
        runs.insert(run.to_string(), Carried::default());
        true
    }

    pub(crate) fn claim_or_poke(&self, run: &str, cancel: bool) -> Claim {
        let mut runs = self.held();
        match runs.get_mut(run) {
            Some(carried) => {
                carried.poked = true;
                carried.cancelled |= cancel;
                Claim::Poked
            }
            None => {
                runs.insert(run.to_string(), Carried::default());
                Claim::Taken
            }
        }
    }

    pub(crate) fn claim_waiting(&self, run: &str) {
        let mut runs = self.held();
        while runs.contains_key(run) {
            runs = self
                .freed
                .wait(runs)
                .unwrap_or_else(PoisonError::into_inner);
        }
        runs.insert(run.to_string(), Carried::default());
    }

    pub(crate) fn release(&self, run: &str) -> bool {
        let mut runs = self.held();
        if let Some(carried) = runs.get_mut(run)
            && carried.poked
        {
            carried.poked = false;
            return false;
        }
        runs.remove(run);
        self.freed.notify_all();
        true
    }

    pub(crate) fn free(&self, run: &str) {
        self.held().remove(run);
        self.freed.notify_all();
    }

    pub(crate) fn cancelled(&self, run: &str) -> bool {
        self.held()
            .get(run)
            .is_some_and(|carried| carried.cancelled)
    }
}

#[cfg(test)]
mod tests;
