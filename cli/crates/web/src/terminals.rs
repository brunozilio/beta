use crate::board::{CHECKED, STUCK, head};
use crate::connecting::bearer;
use crate::door::token;
use crate::site::{Site, object, refuse, reply};
use access::Principal;
use httpd::{Request, Responder};
use json::Value;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

const MOST: usize = 256;
const BUSY: Duration = Duration::from_secs(5);
const ALIVE: &str = "data: {\"type\":\"alive\"}\n\n";

pub struct Reached {
    pub root: String,
    pub socket: TcpStream,
}

pub type Reach = Arc<dyn Fn(&Principal) -> Result<Reached, String> + Send + Sync>;

struct Writer {
    socket: TcpStream,
    last: u64,
}

struct Link {
    person: Principal,
    socket: TcpStream,
    writer: Arc<Mutex<Writer>>,
}

#[derive(Clone)]
pub struct Terminals {
    reach: Reach,
    links: Arc<Mutex<HashMap<String, Link>>>,
}

fn field<'a>(query: &'a str, name: &str) -> &'a str {
    let mut pairs = query.split('&').filter_map(|each| each.split_once('='));
    pairs
        .find(|(each, _)| *each == name)
        .map_or("", |(_, value)| value)
}

impl Terminals {
    pub fn new(reach: Reach) -> Terminals {
        Terminals {
            reach,
            links: Arc::default(),
        }
    }

    fn links(&self) -> MutexGuard<'_, HashMap<String, Link>> {
        self.links.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn opened(&self, person: &Principal) -> Result<(String, Reached), String> {
        if self.links().len() >= MOST {
            return Err("too many terminals are connected; close one and try again".to_string());
        }
        let reached = (self.reach)(person)?;
        let failed = |error: std::io::Error| format!("cannot keep the connection: {error}");
        let socket = reached.socket.try_clone().map_err(failed)?;
        socket.set_write_timeout(Some(BUSY)).map_err(failed)?;
        let id = token()?;
        let writer = Writer {
            socket: socket.try_clone().map_err(failed)?,
            last: 0,
        };
        let link = Link {
            person: person.clone(),
            socket,
            writer: Arc::new(Mutex::new(writer)),
        };
        self.links().insert(id.clone(), link);
        Ok((id, reached))
    }

    fn typed(&self, person: &Principal, query: &str, body: &[u8]) -> Result<(), String> {
        let gone = || "that terminal is no longer connected".to_string();
        let writer = self
            .links()
            .get(field(query, "link"))
            .filter(|link| link.person == *person)
            .map(|link| Arc::clone(&link.writer))
            .ok_or_else(gone)?;
        let turn: u64 = field(query, "turn").parse().map_err(|_| gone())?;
        let mut writer = writer.lock().unwrap_or_else(PoisonError::into_inner);
        if turn > writer.last + 1 {
            return Err(gone());
        }
        if turn <= writer.last {
            return Ok(());
        }
        writer.socket.write_all(body).map_err(|_| gone())?;
        writer.last = turn;
        Ok(())
    }

    fn follows(&self, person: &Principal, query: &str) {
        let old = field(query, "after");
        let theirs = self
            .links()
            .get(old)
            .is_some_and(|link| link.person == *person);
        if theirs {
            self.closed(old);
        }
    }

    fn closed(&self, id: &str) {
        if let Some(link) = self.links().remove(id) {
            let _ = link.socket.shutdown(Shutdown::Both);
        }
    }
}

fn told(mut person: TcpStream, linked: &str, socket: TcpStream, stays: impl Fn() -> bool) {
    let begun = head(200, "text/event-stream", None);
    let first = format!("{begun}data: {linked}\n\n");
    let timed = socket.set_read_timeout(Some(CHECKED));
    if timed.is_err() || person.write_all(first.as_bytes()).is_err() {
        return;
    }
    let mut reader = BufReader::new(socket);
    let mut line = Vec::new();
    let mut checked = Instant::now();
    loop {
        let sent = match reader.read_until(b'\n', &mut line) {
            Ok(0) => return,
            Ok(_) => {
                let text = String::from_utf8_lossy(&line);
                let sent = format!("data: {}\n\n", text.trim_end());
                line.clear();
                person.write_all(sent.as_bytes())
            }
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                person.write_all(ALIVE.as_bytes())
            }
            Err(_) => return,
        };
        if sent.is_err() {
            return;
        }
        if checked.elapsed() >= CHECKED {
            if !stays() {
                return;
            }
            checked = Instant::now();
        }
    }
}

impl Site {
    pub(crate) fn terminal(
        &self,
        request: &Request,
        responder: &mut Responder,
    ) -> Result<(), String> {
        let token = bearer(request).unwrap_or("").to_string();
        let Some(who) = self.door.inside(&token) else {
            return refuse(responder, 401, "enter first");
        };
        let Some(terminals) = self.terminals.clone() else {
            return refuse(responder, 404, "this server takes no terminals");
        };
        if request.path.ends_with("/keys") {
            return match terminals.typed(&who, &request.query, &request.body) {
                Ok(()) => reply(responder, 200, &[], &object(Vec::new())),
                Err(problem) => refuse(responder, 404, &problem),
            };
        }
        terminals.follows(&who, &request.query);
        let (id, reached) = match terminals.opened(&who) {
            Ok(opened) => opened,
            Err(problem) => return refuse(responder, 503, &problem),
        };
        (self.noted)(Some(&who), "terminal");
        let linked = object(vec![
            ("type", Value::String("linked".to_string())),
            ("link", Value::String(id.clone())),
            ("root", Value::String(reached.root)),
        ])
        .to_json();
        let person = match responder.take() {
            Ok(person) => person,
            Err(problem) => {
                terminals.closed(&id);
                return Err(problem);
            }
        };
        let _ = person
            .set_write_timeout(Some(STUCK))
            .and_then(|()| person.set_nodelay(true));
        let door = self.door.clone();
        thread::spawn(move || {
            told(person, &linked, reached.socket, || {
                door.inside(&token).is_some_and(|person| person == who)
            });
            terminals.closed(&id);
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests;
