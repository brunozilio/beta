use json::Value;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Clone, Default)]
pub struct Listeners(Arc<Mutex<Vec<Sender<Arc<Value>>>>>);

impl Listeners {
    pub fn listen(&self) -> Receiver<Arc<Value>> {
        let (sender, receiver) = channel();
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.push(sender);
        receiver
    }

    pub fn close(&self) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }

    pub fn tell(&self, event: Value) {
        let event = Arc::new(event);
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|each| each.send(Arc::clone(&event)).is_ok());
    }
}
