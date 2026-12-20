use std::io::{BufRead, BufReader};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use access::Principal;
use json::Value;

use super::viewer::carried;
use super::{CLOSE, Joined, Link, Status, meta};
use crate::daemon::pages::Page;
use crate::files::{self, read_ports};
use crate::line;
use crate::roles::{Role, WRONG_KEY};
use crate::value::{kind, object, string, text, whole};

const CONNECT_WAIT: Duration = Duration::from_millis(500);
const REPLY_WAIT: Duration = Duration::from_secs(3);
const PAGE_WAIT: Duration = Duration::from_secs(45);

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
    let ports = read_ports(home).ok_or("the daemon is not running")?;
    let address = SocketAddr::from(([127, 0, 0, 1], ports.agent));
    let socket = TcpStream::connect_timeout(&address, CONNECT_WAIT)
        .map_err(|_| "the daemon is not running".to_string())?;
    line::prompt(&socket);
    Ok(socket)
}

pub fn seated(home: &Path, person: &Principal) -> Result<TcpStream, String> {
    let socket = dial(home)?;
    let key = Role::Viewer.held(home)?;
    let person = object(vec![
        ("id", string(person.id.as_str())),
        ("name", string(person.name.as_str())),
        ("role", string(person.role.name())),
    ]);
    let hello = object(vec![
        ("type", string("view")),
        ("key", string(key)),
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
        let socket = dial(joining.home)?;
        let key = Role::Session.held(joining.home)?;
        let shown = self.state().shown();
        let mut register = meta(&status, shown);
        if let Value::Object(fields) = &mut register {
            fields[0].1 = string("register");
            fields.push(("key".to_string(), string(key)));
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
    let keys = [Role::Control.held(home)?, files::key(home)?];
    let mut answer = Err(WRONG_KEY.to_string());
    for key in keys {
        let socket = dial(home)?;
        let mut fields = vec![("type", string(kind)), ("key", string(key))];
        fields.extend(given.iter().cloned());
        answer = exchange_within(&socket, &object(fields), within).map(|(reply, _)| reply);
        if answer.as_ref().err().map(String::as_str) != Some(WRONG_KEY) {
            break;
        }
    }
    answer
}

fn control(home: &Path, kind: &str, given: Option<(&str, bool)>) -> Result<Value, String> {
    let given = given.map(|(name, on)| (name, Value::Bool(on)));
    asked(home, (kind, given.into_iter().collect()), REPLY_WAIT)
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
        phone: figure("phone"),
        web: text(&status, "web").to_string(),
        pages: pages.map(str::to_string).collect(),
    })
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
