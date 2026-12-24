use std::io::{BufRead, BufReader, ErrorKind, Read};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::thread;
use std::time::{Duration, Instant};

use json::Value;

use super::Working;
use super::events::{Events, delivered};
use super::idle::{Cause, Quiet};
use super::noted;
use super::pages::Pages;
use super::web::Web;
use crate::line;
use crate::roles::{Keys, WRONG_KEY};
use crate::value::{kind, object, string};

mod asked;
mod proved;

use asked::told;
use proved::greeted;

const FIRST_LINE_WAIT: Duration = Duration::from_secs(5);
const LARGEST_LINE: u64 = 8 * 1024 * 1024;

struct Hurried {
    socket: TcpStream,
    deadline: Instant,
}

impl Read for Hurried {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let left = self.deadline.checked_duration_since(Instant::now());
        let Some(left) = left.filter(|left| !left.is_zero()) else {
            return Err(ErrorKind::TimedOut.into());
        };
        self.socket.set_read_timeout(Some(left))?;
        self.socket.read(buffer)
    }
}

struct Lines<R: Read> {
    reader: BufReader<R>,
    largest: u64,
}

impl<R: Read> Iterator for Lines<R> {
    type Item = String;

    fn next(&mut self) -> Option<String> {
        let mut line = Vec::new();
        let mut capped = self.reader.by_ref().take(self.largest + 1);
        let read = capped.read_until(b'\n', &mut line).ok()?;
        let whole = line.ends_with(b"\n");
        if read == 0 || (!whole && read as u64 > self.largest) {
            return None;
        }
        let text = String::from_utf8(line).ok()?;
        Some(text.trim_end_matches(['\n', '\r']).to_string())
    }
}

pub struct Control {
    pub home: PathBuf,
    pub keys: Keys,
    pub stop: Sender<Cause>,
    pub built: u64,
    pub events: Events,
    pub pages: Arc<dyn Pages>,
    pub web: Arc<dyn Web>,
    pub quiet: Quiet,
    pub working: Working,
    pub runs: Working,
    pub started: u64,
}

pub fn listen(listener: TcpListener, control: Arc<Control>) {
    for socket in listener.incoming() {
        let Ok(socket) = socket else {
            continue;
        };
        line::prompt(&socket);
        let control = Arc::clone(&control);
        thread::spawn(move || serve(&control, socket));
    }
}

fn reply(socket: &TcpStream, value: &Value) -> bool {
    line::send(socket, &value.to_json()).is_ok()
}

fn serve(control: &Control, socket: TcpStream) {
    let Ok(reading) = socket.try_clone() else {
        return;
    };
    let hurried = Hurried {
        socket: reading,
        deadline: Instant::now() + FIRST_LINE_WAIT,
    };
    let mut lines = Lines {
        reader: BufReader::new(hurried),
        largest: LARGEST_LINE,
    };
    let Some(first) = lines.next() else {
        return;
    };
    let first = json::parse(&first).unwrap_or(Value::Null);
    let Some(proved) = greeted(control, &socket, first, &mut lines) else {
        return;
    };
    let hello = &proved.hello;
    if kind(hello) == "event" {
        let told = delivered(&control.events, hello);
        noted::delivered(&control.home, hello, &told);
        reply(&socket, &told);
        return;
    }
    if !proved.admitted(control) {
        let refused = object(vec![("type", string("error")), ("text", string(WRONG_KEY))]);
        noted::refused(&control.home, hello);
        reply(&socket, &refused);
        return;
    }
    control.quiet.touch();
    noted::asked(&control.home, hello);
    match told(control, hello) {
        Some(told) => {
            reply(&socket, &told);
        }
        None => stop(control, &socket, hello),
    }
}

fn stop(control: &Control, socket: &TcpStream, hello: &Value) {
    if hello.get("all") == Some(&Value::Bool(true)) {
        control.pages.close_all();
    }
    reply(socket, &object(vec![("type", string("stopping"))]));
    let _ = control.stop.send(Cause::Asked);
}

#[cfg(test)]
mod tests;
