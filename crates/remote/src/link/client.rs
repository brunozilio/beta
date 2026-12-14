use std::io::{BufRead, BufReader, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use json::Value;

use super::{CLOSE, Link, Status, meta};
use crate::files::{self, read_ports};
use crate::roles::{Role, WRONG_KEY};
use crate::value::{kind, object, string, text};

const CONNECT_WAIT: Duration = Duration::from_millis(500);
const REPLY_WAIT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Terminal,
    Phone,
}

impl Origin {
    fn name(self) -> &'static str {
        match self {
            Origin::Terminal => "terminal",
            Origin::Phone => "phone",
        }
    }
}

pub fn dial(home: &Path) -> Result<TcpStream, String> {
    let ports = read_ports(home).ok_or("the remote daemon is not running")?;
    let address = SocketAddr::from(([127, 0, 0, 1], ports.agent));
    TcpStream::connect_timeout(&address, CONNECT_WAIT)
        .map_err(|_| "the remote daemon is not running".to_string())
}

pub fn exchange(
    socket: &TcpStream,
    message: &Value,
) -> Result<(Value, BufReader<TcpStream>), String> {
    let mut writer = socket;
    writeln!(writer, "{}", message.to_json())
        .map_err(|e| format!("the remote daemon closed the connection: {e}"))?;
    socket
        .set_read_timeout(Some(REPLY_WAIT))
        .map_err(|e| format!("cannot wait for the remote daemon: {e}"))?;
    let mut reader = BufReader::new(
        socket
            .try_clone()
            .map_err(|e| format!("cannot keep the remote link: {e}"))?,
    );
    let mut line = String::new();
    reader
        .read_line(&mut line)
        .map_err(|e| format!("the remote daemon did not answer: {e}"))?;
    socket
        .set_read_timeout(None)
        .map_err(|e| format!("cannot keep the remote link: {e}"))?;
    let reply = json::parse(line.trim()).map_err(|_| "the remote daemon did not answer")?;
    match kind(&reply) {
        "error" => Err(text(&reply, "text").to_string()),
        _ => Ok((reply, reader)),
    }
}

pub struct Joining<'a> {
    pub home: &'a Path,
    pub session: &'a str,
    pub origin: Origin,
    pub ticket: Option<&'a str>,
}

impl Link {
    pub fn connect(&self, joining: &Joining, status: Status) -> Result<(), String> {
        let socket = dial(joining.home)?;
        let key = Role::Session.held(joining.home)?;
        let mut register = meta(&status, "idle");
        if let Value::Object(fields) = &mut register {
            fields[0].1 = string("register");
            fields.push(("key".to_string(), string(key)));
            fields.push(("id".to_string(), string(joining.session)));
            fields.push(("origin".to_string(), string(joining.origin.name())));
            fields.push(("ticket".to_string(), string(joining.ticket.unwrap_or(""))));
        }
        let (_, reader) = exchange(&socket, &register)?;
        let (outbox, inbox) = channel();
        {
            let mut state = self.state();
            state.outbox = Some(outbox);
            state.session = joining.session.to_string();
            state.headless = joining.origin == Origin::Phone;
            state.ended = false;
            state.status = status;
        }
        thread::spawn(move || write(socket, &inbox));
        let link = self.clone();
        thread::spawn(move || read(&link, reader));
        Ok(())
    }
}

fn write(mut socket: TcpStream, inbox: &Receiver<String>) {
    for line in inbox {
        if line == CLOSE || writeln!(socket, "{line}").is_err() {
            break;
        }
    }
    let _ = socket.shutdown(Shutdown::Both);
}

fn read(link: &Link, reader: BufReader<TcpStream>) {
    for line in reader.lines() {
        let Ok(line) = line else {
            break;
        };
        link.receive(&line);
    }
    link.unlink();
}

fn control(home: &Path, kind: &str, on: Option<bool>) -> Result<Value, String> {
    let keys = [Role::Control.held(home)?, files::key(home)?];
    let mut answer = Err(WRONG_KEY.to_string());
    for key in keys {
        let socket = dial(home)?;
        let mut fields = vec![("type", string(kind)), ("key", string(key))];
        fields.extend(on.map(|on| ("on", Value::Bool(on))));
        answer = exchange(&socket, &object(fields)).map(|(reply, _)| reply);
        if answer.as_ref().err().map(String::as_str) != Some(WRONG_KEY) {
            break;
        }
    }
    answer
}

pub fn running(home: &Path) -> bool {
    built(home).is_some()
}

pub fn built(home: &Path) -> Option<u64> {
    let pong = control(home, "ping", None).ok()?;
    let built = pong.get("built").and_then(Value::as_f64).unwrap_or(0.0);
    Some(built as u64)
}

pub fn stop(home: &Path) -> Result<(), String> {
    control(home, "stop", None).map(|_| ())
}

pub fn phones(home: &Path, on: bool) -> Result<u16, String> {
    let reply = control(home, "phones", Some(on))?;
    let port = reply.get("port").and_then(Value::as_f64).unwrap_or(0.0);
    u16::try_from(port as u64).map_err(|_| "the remote daemon gave no phone port".to_string())
}
