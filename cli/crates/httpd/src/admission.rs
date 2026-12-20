use crate::request::caller;
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Default)]
struct Counts {
    all: usize,
    each: HashMap<IpAddr, usize>,
}

pub(crate) struct Admission {
    counts: Mutex<Counts>,
    most: usize,
    each: usize,
}

pub(crate) struct Admitted {
    admission: Arc<Admission>,
    caller: Option<IpAddr>,
}

impl Admission {
    pub(crate) fn new(most: usize, each: usize) -> Arc<Admission> {
        Arc::new(Admission {
            counts: Mutex::default(),
            most: most.max(1),
            each: each.max(1),
        })
    }

    fn counts(&self) -> MutexGuard<'_, Counts> {
        self.counts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn admit(self: &Arc<Self>, peer: IpAddr) -> Option<Admitted> {
        let caller = caller(peer);
        let mut counts = self.counts();
        if counts.all >= self.most {
            return None;
        }
        if let Some(caller) = caller {
            let held = counts.each.entry(caller).or_default();
            if *held >= self.each {
                return None;
            }
            *held += 1;
        }
        counts.all += 1;
        Some(Admitted {
            admission: Arc::clone(self),
            caller,
        })
    }
}

impl Drop for Admitted {
    fn drop(&mut self) {
        let mut counts = self.admission.counts();
        counts.all = counts.all.saturating_sub(1);
        let Some(caller) = self.caller else {
            return;
        };
        if let Some(held) = counts.each.get_mut(&caller) {
            *held = held.saturating_sub(1);
            if *held == 0 {
                counts.each.remove(&caller);
            }
        }
    }
}

#[cfg(test)]
mod tests;
