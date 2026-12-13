use crate::front::{DesktopFront, Update, Wake};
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
}

impl Handle {
    pub fn start(root: String, trusted: bool, wake: Wake) -> Handle {
        let (lines, heard) = channel::<String>();
        let (out, updates) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let front = DesktopFront::new(out.clone(), wake.clone(), Arc::clone(&stop));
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
        }
    }

    pub fn send(&self, line: &str) -> bool {
        self.lines.send(line.to_string()).is_ok()
    }

    pub fn interrupt(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}
