use std::io::{BufRead, BufReader, ErrorKind, Read};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use access::{Identity, Principal};
use json::Value;

use super::events::{Events, delivered};
use super::gate::Gate;
use super::idle::{Cause, Quiet};
use super::noted;
use super::pages::Pages;
use super::router::Router;
use super::watched::watch;
use super::web::Web;
use super::{Launch, Working};
use crate::files;
use crate::line;
use crate::link::CLOSE;
use crate::roles::{Keys, WRONG_KEY};
use crate::value::{kind, object, string, text};

mod asked;
mod proved;

use asked::told;
use proved::greeted;

const FIRST_LINE_WAIT: Duration = Duration::from_secs(5);
const LARGEST_LINE: u64 = 8 * 1024 * 1024;

struct Hurried {
    socket: TcpStream,
    deadline: Option<Instant>,
}

impl Read for Hurried {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        if let Some(deadline) = self.deadline {
            let left = deadline.checked_duration_since(Instant::now());
            let Some(left) = left.filter(|left| !left.is_zero()) else {
                return Err(ErrorKind::TimedOut.into());
            };
            self.socket.set_read_timeout(Some(left))?;
        }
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

impl Lines<Hurried> {
    fn unhurried(mut self) -> Option<Self> {
        let hurried = self.reader.get_mut();
        hurried.deadline = None;
        hurried.socket.set_read_timeout(None).ok()?;
        Some(self)
    }
}

pub struct Agents {
    pub router: Router,
    pub home: PathBuf,
    pub keys: Keys,
    pub identity: Arc<dyn Identity>,
    pub stop: Sender<Cause>,
    pub gate: Gate,
    pub launch: Launch,
    pub built: u64,
    pub events: Events,
    pub pages: Arc<dyn Pages>,
    pub web: Arc<dyn Web>,
    pub quiet: Quiet,
    pub working: Working,
    pub started: u64,
}

pub fn listen(listener: TcpListener, agents: Arc<Agents>) {
    for socket in listener.incoming() {
        let Ok(socket) = socket else {
            continue;
        };
        line::prompt(&socket);
        let agents = Arc::clone(&agents);
        thread::spawn(move || serve(&agents, socket));
    }
}

fn reply(socket: &TcpStream, value: &Value) -> bool {
    line::send(socket, &value.to_json()).is_ok()
}

fn entering(agents: &Agents, hello: &Value) -> Option<Principal> {
    let person = || agents.identity.identify(text(hello, "key"));
    (kind(hello) == "phone").then(person).flatten()
}

fn named(person: &Value) -> Principal {
    Principal {
        id: text(person, "id").to_string(),
        name: text(person, "name").to_string(),
        role: access::Role::named(text(person, "role")).unwrap_or(access::Role::Viewer),
    }
}

fn serve(agents: &Agents, socket: TcpStream) {
    let Ok(reading) = socket.try_clone() else {
        return;
    };
    let hurried = Hurried {
        socket: reading,
        deadline: Some(Instant::now() + FIRST_LINE_WAIT),
    };
    let mut lines = Lines {
        reader: BufReader::new(hurried),
        largest: LARGEST_LINE,
    };
    let Some(first) = lines.next() else {
        return;
    };
    let first = json::parse(&first).unwrap_or(Value::Null);
    let Some(proved) = greeted(agents, &socket, first, &mut lines) else {
        return;
    };
    let hello = &proved.hello;
    if kind(hello) == "event" {
        let told = delivered(&agents.events, hello);
        noted::delivered(&agents.home, hello, &told);
        reply(&socket, &told);
        return;
    }
    let person = entering(agents, hello);
    if person.is_none() && !proved.admitted(agents) {
        let refused = object(vec![("type", string("error")), ("text", string(WRONG_KEY))]);
        noted::refused(&agents.home, hello);
        reply(&socket, &refused);
        return;
    }
    agents.quiet.touch();
    if !["register", "view", "phone"].contains(&kind(hello)) {
        noted::asked(&agents.home, hello);
    }
    if let Some(told) = told(agents, hello) {
        reply(&socket, &told);
        return;
    }
    if kind(hello) == "stop" {
        return stop(agents, &socket, hello);
    }
    let Some(lines) = lines.unhurried() else {
        return;
    };
    match kind(hello) {
        "register" => session(agents, &socket, hello, lines),
        _ => {
            let pairs = agents.keys.pairs(text(hello, "key"));
            let afar = hello.get("person").map(named);
            watching(agents, &socket, lines, (person, afar, pairs));
        }
    }
}

fn stop(agents: &Agents, socket: &TcpStream, hello: &Value) {
    if hello.get("all") == Some(&Value::Bool(true)) {
        agents.router.end_all();
        agents.pages.close_all();
    }
    reply(socket, &object(vec![("type", string("stopping"))]));
    let _ = agents.stop.send(Cause::Asked);
}

fn session(agents: &Agents, socket: &TcpStream, hello: &Value, lines: Lines<Hurried>) {
    let Ok(writer) = socket.try_clone() else {
        return;
    };
    let (outbox, inbox) = channel();
    if !reply(socket, &object(vec![("type", string("registered"))])) {
        return;
    }
    let serial = match agents.router.agent_register(hello, outbox) {
        Ok(registered) => registered,
        Err(problem) => {
            reply(
                socket,
                &object(vec![("type", string("error")), ("text", string(problem))]),
            );
            return;
        }
    };
    thread::spawn(move || write(writer, &inbox));
    for line in lines {
        if let Ok(message) = json::parse(&line) {
            agents.router.agent_said(serial, &message);
        }
    }
    agents.router.agent_unlink(serial);
    let _ = socket.shutdown(Shutdown::Both);
}

fn watching(
    agents: &Agents,
    socket: &TcpStream,
    lines: Lines<Hurried>,
    (person, afar, pairs): (Option<Principal>, Option<Principal>, bool),
) {
    let Ok(writer) = socket.try_clone() else {
        return;
    };
    let (outbox, inbox) = channel();
    if pairs {
        files::pair(&agents.home);
    }
    let gone = person.clone().or_else(|| afar.clone());
    let viewer = match person {
        None if afar.is_some() => {
            let person = afar.unwrap_or_else(Principal::owner);
            noted::came(&agents.home, &person, "enter");
            agents.router.seat_link(outbox, person)
        }
        None => agents.router.viewer_link(outbox),
        Some(person) => {
            noted::came(&agents.home, &person, "enter");
            agents.router.phone_link(outbox, person)
        }
    };
    thread::spawn(move || write(writer, &inbox));
    for line in lines {
        let Ok(body) = json::parse(&line) else {
            continue;
        };
        let Some(start) = agents.router.phone_said(viewer, &body) else {
            continue;
        };
        match (agents.launch)(&start) {
            Ok(Some(child)) => watch(&agents.router, start.ticket, child),
            Ok(None) => {}
            Err(problem) => agents.router.failed(&start.ticket, &problem),
        }
    }
    if let Some(person) = gone {
        noted::came(&agents.home, &person, "leave");
    }
    agents.router.phone_unlink(viewer);
    let _ = socket.shutdown(Shutdown::Both);
}

fn write(socket: TcpStream, inbox: &Receiver<String>) {
    for line in inbox {
        if line == CLOSE || line::send(&socket, &line).is_err() {
            break;
        }
    }
    let _ = socket.shutdown(Shutdown::Both);
}

#[cfg(test)]
mod tests;
