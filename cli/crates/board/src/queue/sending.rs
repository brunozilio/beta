use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Default)]
pub struct Sending(Mutex<HashMap<String, Arc<Mutex<()>>>>);

impl Sending {
    fn own(&self, id: &str) -> Arc<Mutex<()>> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|_, own| Arc::strong_count(own) > 1);
        Arc::clone(all.entry(id.to_string()).or_default())
    }

    pub fn alone<T>(&self, id: &str, work: impl FnOnce() -> T) -> T {
        let own = self.own(id);
        let _held = own.lock().unwrap_or_else(PoisonError::into_inner);
        work()
    }
}

#[cfg(test)]
mod tests;
