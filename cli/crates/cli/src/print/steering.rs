use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

#[derive(Default)]
struct Held {
    running: HashSet<String>,
    stopped: HashSet<String>,
    told: HashMap<String, Vec<String>>,
}

#[derive(Default)]
pub struct Steering(Mutex<Held>);

pub fn from_person(said: &str) -> String {
    format!("The person who follows your work writes to you now:\n{said}")
}

impl Steering {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn begun(&self, thread: &str) {
        let mut held = self.held();
        held.running.insert(thread.to_string());
        held.stopped.remove(thread);
    }

    pub fn ended(&self, thread: &str) -> Vec<String> {
        let mut held = self.held();
        held.running.remove(thread);
        match held.stopped.remove(thread) {
            true => {
                held.told.remove(thread);
                Vec::new()
            }
            false => held.told.remove(thread).unwrap_or_default(),
        }
    }

    pub fn tell(&self, thread: &str, said: &str) -> bool {
        let mut held = self.held();
        let runs = held.running.contains(thread);
        if runs {
            let told = held.told.entry(thread.to_string()).or_default();
            told.push(said.to_string());
        }
        runs
    }

    pub fn stop(&self, thread: &str) {
        let mut held = self.held();
        if held.running.contains(thread) {
            held.stopped.insert(thread.to_string());
        }
    }

    pub fn stopped(&self, thread: &str) -> bool {
        self.held().stopped.contains(thread)
    }

    pub fn heard(&self, thread: &str) -> Option<String> {
        let said = self.held().told.remove(thread)?;
        (!said.is_empty()).then(|| from_person(&said.join("\n\n")))
    }
}

#[cfg(test)]
mod tests;
