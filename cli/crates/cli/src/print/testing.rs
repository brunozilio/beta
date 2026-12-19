use super::args::Format;
use super::front::Printer;
use super::inbox::Inbox;
use json::Value;
use std::io::{self, Write};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub struct Sink(Arc<Mutex<Vec<u8>>>);

impl Write for Sink {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Sink {
    pub fn events(&self) -> Vec<Value> {
        let text = String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned();
        text.lines()
            .map(|line| json::parse(line).unwrap())
            .collect()
    }
}

pub fn talking(replies: &[&str]) -> (Printer<Sink>, Sink, Inbox) {
    let sink = Sink::default();
    let inbox = Inbox::default();
    for reply in replies {
        inbox.take(reply);
    }
    let printer = Printer::new(sink.clone(), Format::Jsonl).talking(inbox.clone());
    (printer, sink, inbox)
}

pub fn kind(event: &Value) -> &str {
    event.get("type").and_then(Value::as_str).unwrap_or("")
}
