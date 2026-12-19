mod breakers;
mod draft;
mod journal;
mod machine;
mod steps;
mod tracer;

pub use breakers::MemoryBreakers;
pub use draft::{Draft, workflow};
pub use journal::{MemoryJournal, entries};
pub use machine::{NOW_MS, ScriptedHttp, SeededRandom, Sent, TestClock};
pub use steps::ScriptedSteps;
pub use tracer::RecordingTracer;

use std::sync::{Mutex, MutexGuard};

pub(crate) fn held<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests;
