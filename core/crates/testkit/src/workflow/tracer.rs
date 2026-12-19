use crate::workflow::held;
use sdk::workflow::{Span, Tracer};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Default)]
pub struct RecordingTracer {
    spans: Mutex<Vec<Span>>,
    exports: AtomicUsize,
}

impl RecordingTracer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn spans(&self) -> Vec<Span> {
        held(&self.spans).clone()
    }

    pub fn exports(&self) -> usize {
        self.exports.load(Ordering::SeqCst)
    }
}

impl Tracer for RecordingTracer {
    fn record(&self, span: Span) {
        held(&self.spans).push(span);
    }

    fn export(&self) -> Result<(), String> {
        self.exports.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}
