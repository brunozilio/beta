use super::RELEASE;
use crate::codec::Fields;
use crate::peer::Peer;
use sdk::State;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, Weak};

pub struct Handle {
    pub id: u64,
    peer: Weak<Peer>,
}

impl Handle {
    pub fn new(id: u64, peer: Weak<Peer>) -> Handle {
        Handle { id, peer }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        if let Some(peer) = self.peer.upgrade() {
            let _ = peer.notify(RELEASE, Fields::new().with("state", &self.id).done());
        }
    }
}

#[derive(Default)]
pub struct States {
    next: AtomicU64,
    kept: Mutex<HashMap<u64, State>>,
}

impl States {
    fn held(&self) -> MutexGuard<'_, HashMap<u64, State>> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn keep(&self, state: State) -> u64 {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        self.held().insert(id, state);
        id
    }

    pub fn take(&self, id: u64) -> Result<State, String> {
        self.held().remove(&id).ok_or_else(|| {
            "the plugin no longer holds that stream; send the turn again".to_string()
        })
    }

    pub fn put_back(&self, id: u64, state: State) {
        self.held().insert(id, state);
    }

    pub fn release(&self, id: u64) {
        self.held().remove(&id);
    }

    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.held().len()
    }
}
