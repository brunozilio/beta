use super::{Spoken, Switch};
use commands::voice::{Chosen, Place, Voice as _};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};

type Mouth = Arc<Mutex<Option<Sender<Spoken>>>>;

pub struct Relay {
    switch: Switch<'static>,
    mouth: Mouth,
    heard: Receiver<String>,
}

fn held<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Relay {
    pub fn new(home: PathBuf) -> Relay {
        let mouth: Mouth = Arc::default();
        let kept = Arc::clone(&mouth);
        let tap = Box::new(move |to| *held(&kept) = to);
        let (ears, heard) = mpsc::channel();
        let ears = Mutex::new(ears);
        let hear = Arc::new(move |text| {
            let _ = held(&ears).send(text);
        });
        Relay {
            switch: Switch::new(home, tap, hear),
            mouth,
            heard,
        }
    }

    pub fn turn(&self, name: &str) -> Result<(), String> {
        if name.is_empty() {
            self.switch.stop();
            return Ok(());
        }
        let chosen = Chosen {
            name: name.to_string(),
            runs: Place::Here,
        };
        self.switch.start(&chosen)
    }

    pub fn speak(&self, kind: &str, text: &str) {
        let Some(spoken) = Spoken::read(kind, text) else {
            return;
        };
        if let Some(mouth) = held(&self.mouth).as_ref() {
            let _ = mouth.send(spoken);
        }
    }

    pub fn heard(&self) -> Vec<String> {
        self.heard.try_iter().collect()
    }
}
