use crate::front::{DesktopFront, Pictures, Update, Wake};
use cli::embed::{self, Opening};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

pub use embed::{trust, trusted};

/// One running session: lines go in, updates come out, on its own thread.
pub struct Handle {
    lines: Sender<String>,
    pub updates: Receiver<Update>,
    stop: Arc<AtomicBool>,
    pictures: Pictures,
}

impl Handle {
    pub fn start(root: String, trusted: bool, wake: Wake) -> Handle {
        let (lines, heard) = channel::<String>();
        let (out, updates) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let pictures = Pictures::default();
        let front = DesktopFront::new(out.clone(), wake.clone(), Arc::clone(&stop))
            .with_pictures(Arc::clone(&pictures));
        thread::spawn(move || {
            let providers = builtin::ai_providers::registry::registry();
            let ended = embed::run(providers, Opening { root, trusted }, &front, &heard);
            let _ = out.send(Update::Ended(ended));
            wake();
        });
        Handle {
            lines,
            updates,
            stop,
            pictures,
        }
    }

    pub fn send(&self, line: &str) -> bool {
        self.lines.send(line.to_string()).is_ok()
    }

    pub fn attach(&self, media_type: &str, bytes: Vec<u8>) {
        if let Ok(mut held) = self.pictures.lock() {
            held.push(commands::Picture {
                media_type: media_type.to_string(),
                bytes,
            });
        }
    }

    pub fn attached(&self) -> usize {
        self.pictures.lock().map_or(0, |held| held.len())
    }

    pub fn interrupt(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}
