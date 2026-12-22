use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

type Slot = Arc<Mutex<Option<(Instant, Arc<String>)>>>;

#[derive(Default)]
pub struct Sharing(Mutex<HashMap<String, Slot>>);

impl Sharing {
    pub fn read(&self, id: &str, work: impl FnOnce() -> String) -> Arc<String> {
        let asked = Instant::now();
        let slot = {
            let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            Arc::clone(all.entry(id.to_string()).or_default())
        };
        let found = {
            let mut held = slot.lock().unwrap_or_else(PoisonError::into_inner);
            match &*held {
                Some((since, found)) if *since >= asked => Arc::clone(found),
                _ => {
                    let since = Instant::now();
                    let found = Arc::new(work());
                    *held = Some((since, Arc::clone(&found)));
                    found
                }
            }
        };
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if Arc::strong_count(&slot) == 2 {
            all.remove(id);
        }
        found
    }
}

#[cfg(test)]
mod tests;
