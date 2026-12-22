use std::io::{self, BufRead, BufReader};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use access::Principal;
use json::Value;

use super::proved::{proved, unproven};
use super::viewer::carried;
use super::{CLOSE, Joined, Link, Status, meta};
use crate::daemon::pages::Page;
use crate::files::read_ports;
use crate::line;
use crate::roles::Role;
use crate::value::{kind, object, string, text, whole};

const CONNECT_WAIT: Duration = Duration::from_millis(500);
const REPLY_WAIT: Duration = Duration::from_secs(3);
const PAGE_WAIT: Duration = Duration::from_secs(45);
const NOT_RUNNING: &str = "the daemon is not running";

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

fn unreached(problem: io::Error) -> String {
    match problem.kind() {
        io::ErrorKind::ConnectionRefused => NOT_RUNNING.to_string(),
        _ => format!("the daemon did not answer: {problem}"),
    }
}

pub fn dial(home: &Path, role: Role) -> Result<(TcpStream, String), String> {
    let ports = read_ports(home).ok_or(NOT_RUNNING)?;
    let address = SocketAddr::from(([127, 0, 0, 1], ports.agent));
    let socket = TcpStream::connect_timeout(&address, CONNECT_WAIT).map_err(unreached)?;
    line::prompt(&socket);
    let proof = proved(&socket, home, role)?;
    Ok((socket, proof))
}

pub fn seated(home: &Path, person: &Principal) -> Result<TcpStream, String> {
    let (socket, proof) = dial(home, Role::Viewer)?;
    let person = object(vec![
        ("id", string(person.id.as_str())),
        ("name", string(person.name.as_str())),
        ("role", string(person.role.name())),
    ]);
    let hello = object(vec![
        ("type", string("view")),
        ("proof", string(proof)),
        ("person", person),
    ]);
    line::send(&socket, &hello.to_json())
        .map_err(|e| format!("the daemon closed the connection: {e}"))?;
    Ok(socket)
}

pub fn exchange(
    socket: &TcpStream,
    message: &Value,
) -> Result<(Value, BufReader<TcpStream>), String> {
    exchange_within(socket, message, REPLY_WAIT)
}

fn exchange_within(
    socket: &TcpStream,
    message: &Value,
    within: Duration,
) -> Result<(Value, BufReader<TcpStream>), String> {
    line::send(socket, &message.to_json())
        .map_err(|e| format!("the daemon closed the connection: {e}"))?;
    socket
        .set_read_timeout(Some(within))
        .map_err(|e| format!("cannot wait for the daemon: {e}"))?;
    let mut reader = BufReader::new(
        socket
            .try_clone()
            .map_err(|e| format!("cannot keep the remote link: {e}"))?,
    );
    let mut line = String::new();
    reader
        .read_line(&mut line)
        .map_err(|e| format!("the daemon did not answer: {e}"))?;
    socket
        .set_read_timeout(None)
        .map_err(|e| format!("cannot keep the remote link: {e}"))?;
    let reply = json::parse(line.trim()).map_err(|_| "the daemon did not answer")?;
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
        let generation = self.state().generation;
        self.rejoin(joining, status, generation)
    }

    pub(super) fn rejoin(
        &self,
        joining: &Joining,
        status: Status,
        expected: u64,
    ) -> Result<(), String> {
        let (socket, proof) = dial(joining.home, Role::Session)?;
        let shown = self.state().shown();
        let mut register = meta(&status, shown);
        if let Value::Object(fields) = &mut register {
            fields[0].1 = string("register");
            fields.push(("proof".to_string(), string(proof)));
            fields.push(("id".to_string(), string(joining.session)));
            fields.push(("origin".to_string(), string(joining.origin.name())));
            fields.push(("ticket".to_string(), string(joining.ticket.unwrap_or(""))));
        }
        let (_, reader) = exchange(&socket, &register)?;
        let (outbox, inbox) = channel();
        let generation = {
            let mut state = self.state();
            if state.generation != expected {
                let _ = socket.shutdown(Shutdown::Both);
                return Ok(());
            }
            state.generation += 1;
            state.outbox = Some(outbox);
            state.session = joining.session.to_string();
            state.headless = joining.origin == Origin::Phone;
            state.ended = false;
            state.replaced = false;
            state.status = status;
            state.joined = Some(Joined {
                home: joining.home.to_path_buf(),
                origin: joining.origin,
            });
            state.meta();
            state.generation
        };
        thread::spawn(move || write(socket, &inbox));
        let link = self.clone();
        thread::spawn(move || read(&link, reader, generation));
        Ok(())
    }
}

fn write(socket: TcpStream, inbox: &Receiver<String>) {
    for line in inbox {
        if line == CLOSE || line::send(&socket, &line).is_err() {
            break;
        }
    }
    let _ = socket.shutdown(Shutdown::Both);
}

fn read(link: &Link, reader: BufReader<TcpStream>, generation: u64) {
    for line in reader.lines() {
        let Ok(line) = line else {
            break;
        };
        link.receive(&line);
    }
    link.lost(generation);
}

fn asked(
    home: &Path,
    (kind, given): (&str, Vec<(&str, Value)>),
    within: Duration,
) -> Result<Value, String> {
    let (socket, proof) = dial(home, Role::Control)?;
    let mut fields = vec![("type", string(kind)), ("proof", string(proof))];
    fields.extend(given);
    exchange_within(&socket, &object(fields), within).map(|(reply, _)| reply)
}

fn control(home: &Path, kind: &str, given: Option<(&str, bool)>) -> Result<Value, String> {
    let given = given.map(|(name, on)| (name, Value::Bool(on)));
    asked(home, (kind, given.into_iter().collect()), REPLY_WAIT)
}

pub fn running(home: &Path) -> bool {
    built(home).is_some()
}

pub fn built(home: &Path) -> Option<u64> {
    probe(home).ok().flatten()
}

pub fn probe(home: &Path) -> Result<Option<u64>, String> {
    match control(home, "ping", None) {
        Ok(pong) => Ok(Some(
            pong.get("built").and_then(Value::as_f64).unwrap_or(0.0) as u64,
        )),
        Err(problem) if problem == unproven() => Err(problem),
        Err(_) => Ok(None),
    }
}

pub fn stop(home: &Path) -> Result<(), String> {
    control(home, "stop", None).map(|_| ())
}

pub fn stop_all(home: &Path) -> Result<(), String> {
    let given = vec![("all", Value::Bool(true))];
    asked(home, ("stop", given), PAGE_WAIT).map(|_| ())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overview {
    pub version: String,
    pub pid: u64,
    pub started: u64,
    pub sessions: u64,
    pub working: u64,
    pub phone: u64,
    pub pages: Vec<String>,
    pub web: String,
}

pub fn overview(home: &Path) -> Result<Overview, String> {
    let status = control(home, "status", None)?;
    let pages = status.get("pages").and_then(Value::as_array);
    let pages = pages.unwrap_or_default().iter().filter_map(Value::as_str);
    let figure = |key: &str| whole(&status, key).unwrap_or(0);
    Ok(Overview {
        version: text(&status, "version").to_string(),
        pid: figure("pid"),
        started: figure("started"),
        sessions: figure("sessions"),
        working: figure("working"),
        phone: figure("phone"),
        web: text(&status, "web").to_string(),
        pages: pages.map(str::to_string).collect(),
    })
}

pub fn working(home: &Path) -> Result<u64, String> {
    match overview(home) {
        Err(problem) if problem == NOT_RUNNING => Ok(0),
        found => found.map(|found| found.working),
    }
}

pub fn phones(home: &Path, on: bool) -> Result<u16, String> {
    let reply = control(home, "phones", Some(("on", on)))?;
    let port = reply.get("port").and_then(Value::as_f64).unwrap_or(0.0);
    u16::try_from(port as u64).map_err(|_| "the daemon gave no phone port".to_string())
}

pub fn open_page(home: &Path, page: &Page) -> Result<String, String> {
    let given = vec![
        ("on", Value::Bool(true)),
        ("plugin", string(page.plugin)),
        ("workspace", string(page.workspace)),
        ("environment", carried(&page.environment)),
    ];
    let reply = asked(home, ("page", given), PAGE_WAIT)?;
    Ok(text(&reply, "address").to_string())
}

pub fn close_page(home: &Path, plugin: &str) -> Result<bool, String> {
    let given = vec![("on", Value::Bool(false)), ("plugin", string(plugin))];
    let reply = asked(home, ("page", given), PAGE_WAIT)?;
    Ok(reply.get("was") == Some(&Value::Bool(true)))
}

pub fn dismiss(home: &Path, person: &str) -> Result<(), String> {
    let given = vec![("person", string(person))];
    asked(home, ("dismiss", given), REPLY_WAIT).map(|_| ())
}

pub fn web(home: &Path, on: bool) -> Result<String, String> {
    let given = vec![("on", Value::Bool(on))];
    let reply = asked(home, ("web", given), REPLY_WAIT)?;
    Ok(text(&reply, "address").to_string())
}
