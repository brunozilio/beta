use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Default)]
pub struct Errands(Mutex<HashMap<String, usize>>);

pub struct Errand {
    all: Arc<Errands>,
    id: String,
}

impl Errands {
    fn held(&self) -> MutexGuard<'_, HashMap<String, usize>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn begin(self: &Arc<Self>, id: &str) -> Errand {
        *self.held().entry(id.to_string()).or_default() += 1;
        Errand {
            all: Arc::clone(self),
            id: id.to_string(),
        }
    }

    pub fn on(&self, id: &str) -> bool {
        self.held().contains_key(id)
    }
}

impl Drop for Errand {
    fn drop(&mut self) {
        let mut held = self.all.held();
        if let Some(count) = held.get_mut(&self.id) {
            *count -= 1;
            if *count == 0 {
                held.remove(&self.id);
            }
        }
    }
}
