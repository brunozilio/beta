use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

const CHECKS: u32 = 20;
const SHORTEST: Duration = Duration::from_millis(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    Asked,
    Idle,
}

impl Cause {
    pub fn said(self) -> &'static str {
        match self {
            Cause::Asked => "stopped: asked to",
            Cause::Idle => "stopped: nothing left to run",
        }
    }
}

#[derive(Clone)]
pub struct Quiet(Arc<Mutex<Instant>>);

impl Quiet {
    pub fn new() -> Quiet {
        Quiet(Arc::new(Mutex::new(Instant::now())))
    }

    pub fn touch(&self) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Instant::now();
    }

    fn lasted(&self) -> Duration {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .elapsed()
    }

    pub fn watch(
        &self,
        idle: Duration,
        busy: impl Fn() -> bool + Send + 'static,
        stop: Sender<Cause>,
    ) {
        let quiet = self.clone();
        thread::spawn(move || {
            loop {
                thread::sleep((idle / CHECKS).max(SHORTEST));
                if busy() {
                    quiet.touch();
                } else if quiet.lasted() >= idle {
                    let _ = stop.send(Cause::Idle);
                    return;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests;
