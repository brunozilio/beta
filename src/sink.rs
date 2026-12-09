use std::io::{self, Write};
use std::sync::{Arc, Mutex};

use ui::terminal::Terminal;

use crate::app::{Session, lock};

#[derive(Clone, Default)]
pub struct Sink(Arc<Mutex<Vec<u8>>>);

impl Sink {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&lock(&self.0)).into_owned()
    }
}

impl Write for Sink {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        lock(&self.0).extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub fn session() -> (Session<Sink>, Sink) {
    let sink = Sink::default();
    let term = Terminal::new(sink.clone(), Vec::new(), false);
    let ui = Arc::new(Mutex::new(term));
    (Session::new(ui, false, std::time::Duration::ZERO), sink)
}
