mod listen;
mod reading;
mod relay;
mod speak;

pub use relay::Relay;

use super::files::{self, HEARING, SPEAKING};
use apple::audio::Duplex;
use commands::voice::{Chosen, Voice};
use listen::Ears;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use words::tr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Spoken {
    Begin,
    Text(String),
    Pause,
}

impl Spoken {
    pub fn wire(&self) -> (&'static str, &str) {
        match self {
            Spoken::Begin => ("begin", ""),
            Spoken::Text(text) => ("text", text),
            Spoken::Pause => ("pause", ""),
        }
    }

    pub fn read(kind: &str, text: &str) -> Option<Spoken> {
        match kind {
            "begin" => Some(Spoken::Begin),
            "text" => Some(Spoken::Text(text.to_string())),
            "pause" => Some(Spoken::Pause),
            _ => None,
        }
    }
}

pub fn present(home: &Path) -> bool {
    let ready = |model: &files::Model| files::ready(&files::folder(home, model), model.files);
    [SPEAKING, HEARING].iter().all(ready)
}

pub struct Shared {
    stop: AtomicBool,
    silenced: AtomicBool,
    duplex: Duplex,
}

pub struct Live {
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
}

fn readied(ready: &mpsc::Receiver<Result<(), String>>) -> Result<(), String> {
    ready
        .recv()
        .unwrap_or_else(|_| Err(tr!("the voice stopped while starting").to_string()))
}

impl Live {
    fn start(home: &Path, name: &str, ears: Ears) -> Result<(Live, Sender<Spoken>), String> {
        let shared = Arc::new(Shared {
            stop: AtomicBool::new(false),
            silenced: AtomicBool::new(false),
            duplex: Duplex::open(speech::RATE)?,
        });
        let (said, said_to) = mpsc::channel();
        let (ready, readiness) = mpsc::channel();
        let mut live = Live {
            shared: Arc::clone(&shared),
            threads: Vec::new(),
        };
        let speaking = (files::folder(home, &SPEAKING), name.to_string());
        let (held, told) = (Arc::clone(&shared), ready.clone());
        live.threads.push(thread::spawn(move || {
            speak::speak(held, speaking, said_to, told)
        }));
        let hearing = files::folder(home, &HEARING);
        live.threads.push(thread::spawn(move || {
            listen::listen(shared, hearing, ears, ready)
        }));
        readied(&readiness)?;
        readied(&readiness)?;
        Ok((live, said))
    }

    fn alive(&self) -> bool {
        self.threads.iter().all(|thread| !thread.is_finished())
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        self.shared.duplex.hush();
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

pub type Tap<'s> = Box<dyn Fn(Option<Sender<Spoken>>) + Send + Sync + 's>;
pub type Heard = Arc<dyn Fn(String) + Send + Sync>;

pub struct Switch<'s> {
    home: PathBuf,
    tap: Tap<'s>,
    heard: Heard,
    live: Mutex<Option<Live>>,
}

impl<'s> Switch<'s> {
    pub fn new(home: PathBuf, tap: Tap<'s>, heard: Heard) -> Self {
        Switch {
            home,
            tap,
            heard,
            live: Mutex::new(None),
        }
    }

    fn held(&self) -> std::sync::MutexGuard<'_, Option<Live>> {
        self.live
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Voice for Switch<'_> {
    fn on(&self) -> bool {
        self.held().as_ref().is_some_and(Live::alive)
    }

    fn start(&self, chosen: &Chosen) -> Result<(), String> {
        self.stop();
        if !present(&self.home) {
            return Err(tr!(
                "the voice is not on this computer yet; run {} voice download",
                sys::brand::name()
            ));
        }
        let heard = Arc::clone(&self.heard);
        let (live, said) =
            Live::start(&self.home, &chosen.name, Box::new(move |text| heard(text)))?;
        (self.tap)(Some(said));
        *self.held() = Some(live);
        Ok(())
    }

    fn stop(&self) {
        (self.tap)(None);
        self.held().take();
    }
}

#[cfg(test)]
mod tests;
