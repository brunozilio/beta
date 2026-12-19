use std::io::{ErrorKind, Read};
use std::net::{Shutdown, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use encoding::base64;
use json::Value;
use ws::{Message, Reading};

use crate::host::proof::{self, NONCE};
use crate::hub::{BrowserInfo, CLOSE, Hub};
use crate::value::{object, string, text, whole};

const HELLO_WAIT: Duration = Duration::from_secs(10);
const KEEP_ALIVE: Duration = Duration::from_secs(20);
const TICK: Duration = Duration::from_millis(500);
const LARGEST_HELLO: usize = 64 * 1024;
const PONG: &str = "\u{0}pong";

pub fn serve(hub: Hub, key: &[u8; 32], socket: TcpStream) {
    let Some((info, build)) = greeted(&hub, key, &socket) else {
        let _ = socket.shutdown(Shutdown::Both);
        return;
    };
    let Ok(writer) = socket.try_clone() else {
        return;
    };
    let (outbox, inbox) = channel();
    if let Some(expected) = hub.outdated(&build) {
        let _ = outbox.send(reload(expected));
    }
    let connection = hub.link(info, outbox.clone());
    let closed = Arc::new(AtomicBool::new(false));
    thread::spawn(move || write(writer, inbox));
    let pinging = Arc::clone(&closed);
    let keeping = outbox.clone();
    thread::spawn(move || ping(&keeping, &pinging));
    let mut reader = &socket;
    let (answering, limits) = (outbox.clone(), reading(ws::LARGEST));
    loop {
        match ws::read_message(&mut reader, limits) {
            Ok(Message::Text(message)) => receive(&hub, connection, &message),
            Ok(Message::Ping(payload)) => {
                let _ = answering.send(format!("{PONG}{}", base64::encode(&payload)));
            }
            Ok(Message::Close) | Err(_) => break,
        }
    }
    closed.store(true, Ordering::SeqCst);
    hub.unlink(connection);
    let _ = socket.shutdown(Shutdown::Both);
}

fn reload(expected: String) -> String {
    object(vec![
        ("type", string("reload")),
        ("build", string(expected)),
    ])
    .to_json()
}

fn greeted(hub: &Hub, key: &[u8; 32], socket: &TcpStream) -> Option<(BrowserInfo, String)> {
    let nonce = proof::nonce().ok()?;
    let challenge = object(vec![
        ("type", string("challenge")),
        ("nonce", string(base64::encode(&nonce))),
    ]);
    let mut stream = socket;
    ws::write_text(&mut stream, &challenge.to_json()).ok()?;
    let first = first(socket, Instant::now() + HELLO_WAIT)?;
    socket.set_read_timeout(None).ok()?;
    let hello = json::parse(&first).ok()?;
    let Some(welcome) = welcome(key, &nonce, &hello) else {
        if let Some(expected) = hub.outdated(text(&hello, "build")) {
            let _ = ws::write_text(&mut stream, &reload(expected));
        }
        return None;
    };
    let greeted = parse_hello(&hello)?;
    ws::write_text(&mut stream, &welcome).ok()?;
    Some(greeted)
}

fn reading(largest: usize) -> Reading {
    Reading {
        masked: true,
        largest,
    }
}

struct Hurried<'a> {
    socket: &'a TcpStream,
    deadline: Instant,
}

impl Read for Hurried<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let left = self.deadline.checked_duration_since(Instant::now());
        let Some(left) = left.filter(|left| !left.is_zero()) else {
            return Err(ErrorKind::TimedOut.into());
        };
        self.socket.set_read_timeout(Some(left))?;
        self.socket.read(buffer)
    }
}

fn first(socket: &TcpStream, deadline: Instant) -> Option<String> {
    let mut hurried = Hurried { socket, deadline };
    loop {
        match ws::read_message(&mut hurried, reading(LARGEST_HELLO)).ok()? {
            Message::Text(text) => return Some(text),
            Message::Ping(payload) => {
                let mut stream = socket;
                ws::write_pong(&mut stream, &payload).ok()?;
            }
            Message::Close => return None,
        }
    }
}

pub fn welcome(key: &[u8; 32], nonce: &[u8; NONCE], hello: &Value) -> Option<String> {
    let device = text(hello, "deviceId").trim();
    let expected = proof::signed(key, "extension", &[nonce, device.as_bytes()]);
    if !proof::same(text(hello, "proof").as_bytes(), expected.as_bytes()) {
        return None;
    }
    let theirs = proof::nonce_of(text(hello, "nonce"))?;
    let welcome = object(vec![
        ("type", string("welcome")),
        (
            "proof",
            string(proof::signed(key, "hub", &[&theirs, nonce])),
        ),
    ]);
    Some(welcome.to_json())
}

pub fn parse_hello(hello: &Value) -> Option<(BrowserInfo, String)> {
    if text(hello, "type") != "hello" {
        return None;
    }
    let info = BrowserInfo::from_json(hello)?;
    Some((info, text(hello, "build").to_string()))
}

fn write(mut socket: TcpStream, inbox: Receiver<String>) {
    for message in inbox {
        if message == CLOSE {
            break;
        }
        let sent = match message.strip_prefix(PONG) {
            Some(payload) => {
                ws::write_pong(&mut socket, &base64::decode(payload).unwrap_or_default())
            }
            None => ws::write_text(&mut socket, &message),
        };
        if sent.is_err() {
            break;
        }
    }
    let _ = ws::write_close(&mut socket);
    let _ = socket.shutdown(Shutdown::Both);
}

fn ping(outbox: &Sender<String>, closed: &AtomicBool) {
    let message = object(vec![("type", string("ping"))]).to_json();
    let mut waited = Duration::ZERO;
    while !closed.load(Ordering::SeqCst) {
        thread::sleep(TICK);
        waited += TICK;
        if waited < KEEP_ALIVE {
            continue;
        }
        waited = Duration::ZERO;
        if outbox.send(message.clone()).is_err() {
            return;
        }
    }
}

pub fn receive(hub: &Hub, connection: u64, message: &str) {
    let Some(device) = hub.device(connection) else {
        return;
    };
    let Ok(message) = json::parse(message) else {
        return;
    };
    let id = whole(&message, "id").unwrap_or(0);
    match text(&message, "type") {
        "result" => hub.answer(&device, id, result(&message)),
        "paired" => hub.paired(id, connection, text(&message, "name")),
        "rename" => hub.rename(&device, text(&message, "name")),
        _ => {}
    }
}

fn result(message: &Value) -> Result<Value, String> {
    if let Some(error) = message.get("error").and_then(Value::as_str) {
        return Err(error.to_string());
    }
    Ok(message.get("result").cloned().unwrap_or(Value::Null))
}

#[cfg(test)]
mod tests;
