use runtime::held;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

#[derive(Default)]
pub(crate) struct Steering {
    stopped: Mutex<HashSet<String>>,
    told: Mutex<HashMap<String, Vec<String>>>,
}

impl Steering {
    pub(crate) fn stop(&self, thread: &str) {
        held(&self.stopped).insert(thread.to_string());
    }

    pub(crate) fn stopped(&self, thread: &str) -> bool {
        held(&self.stopped).contains(thread)
    }

    pub(crate) fn ended(&self, thread: &str) {
        held(&self.stopped).remove(thread);
        held(&self.told).remove(thread);
    }

    pub(crate) fn tell(&self, thread: &str, text: &str) {
        let mut told = held(&self.told);
        told.entry(thread.to_string())
            .or_default()
            .push(text.to_string());
    }

    pub(crate) fn heard(&self, thread: &str) -> Option<String> {
        let said = held(&self.told).remove(thread)?;
        (!said.is_empty()).then(|| said.join("\n\n"))
    }
}

#[cfg(test)]
mod tests;
