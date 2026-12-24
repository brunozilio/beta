use crate::ranged;
use crate::site::{GUARDS, Site, entry, refuse};
use access::{Permission, Principal};
use httpd::{Request, Responder};
use json::Value;
use std::io::Write;
use std::net::TcpStream;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

pub struct Asked {
    pub method: String,
    pub path: String,
    pub query: String,
    pub body: Vec<u8>,
}

pub struct Answer {
    pub status: u16,
    pub kind: &'static str,
    pub body: Vec<u8>,
    pub lasting: bool,
}

pub enum Heard {
    Said(String),
    Nothing,
    Over,
}

pub type Events = Box<dyn FnMut(Duration) -> Heard + Send>;

pub struct Allowance {
    pub scopes: Vec<String>,
    pub squad: Option<String>,
    pub address: String,
    pub client: String,
}

pub trait Board: Send + Sync {
    fn squads(&self, person: &Principal, alone: bool) -> Value;

    fn tools(&self, person: &Principal, alone: bool, allowance: &Allowance) -> Vec<Value>;

    fn used(
        &self,
        person: &Principal,
        alone: bool,
        allowance: &Allowance,
        asked: (&str, &Value),
    ) -> Result<Value, String>;

    fn answer(&self, asked: &Asked, person: &Principal, alone: bool) -> Answer;

    fn locked(&self) -> bool {
        false
    }

    fn listen(&self, person: &Principal, alone: bool, query: &str) -> Events;
}

pub(crate) const CHECKED: Duration = Duration::from_secs(5);
pub(crate) const STUCK: Duration = Duration::from_secs(30);
const OWN: &str = "/own/";
const EVENTS: &str = "/api/events";
const LASTING: &str = "private, max-age=31536000, immutable";
const POLICY: &str = "default-src 'none'; script-src 'self' 'sha256-iHy2MHQ+uPuJ6Db0VEwixNQDVlrnuM2cWIqrBfniAhU='; style-src 'self' 'unsafe-inline'; connect-src 'self'; img-src 'self' data:; media-src 'self'; font-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

pub(crate) fn head(status: u16, (kind, lasting): (&str, bool), length: Option<usize>) -> String {
    let mut told = format!("HTTP/1.1 {status} Answer\r\nContent-Type: {kind}\r\n");
    if let Some(length) = length {
        told.push_str(&format!("Content-Length: {length}\r\n"));
    }
    for (name, value) in GUARDS {
        let value = match name {
            "Content-Security-Policy" => POLICY,
            "Cache-Control" if lasting => LASTING,
            _ => value,
        };
        told.push_str(&format!("{name}: {value}\r\n"));
    }
    told.push_str("Connection: close\r\n\r\n");
    told
}

pub(crate) fn answered(mut person: TcpStream, answer: &Answer) {
    let head = head(
        answer.status,
        (answer.kind, answer.lasting),
        Some(answer.body.len()),
    );
    let sent = person.write_all(head.as_bytes());
    let _ = sent.and_then(|()| person.write_all(&answer.body));
}

fn streamed(mut person: TcpStream, mut events: Events, stays: impl Fn() -> bool) {
    let begun = head(200, ("text/event-stream", false), None);
    if person.write_all(begun.as_bytes()).is_err() {
        return;
    }
    let mut checked = Instant::now();
    loop {
        match events(CHECKED) {
            Heard::Over => return,
            Heard::Nothing => {}
            Heard::Said(text) => {
                if person.write_all(text.as_bytes()).is_err() {
                    return;
                }
            }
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
    pub(crate) fn ready(&self) -> bool {
        self.board.is_some()
    }

    pub(crate) fn boards(&self, path: &str, request: &Request) -> bool {
        let read_elsewhere = request.method == "GET" && self.foreign(request);
        !path.starts_with(OWN) && self.ready() && !read_elsewhere && self.entered(request).is_some()
    }

    pub(crate) fn relay(&self, request: &Request, responder: &mut Responder) -> Result<(), String> {
        if self.foreign(request) || (request.method != "GET" && !self.ours(request)) {
            (self.noted)(self.entered(request).as_ref(), "change refused");
            return refuse(responder, 403, "ask from the server's own page");
        }
        let (Some(who), Some(board)) = (self.inside(request), self.board.clone()) else {
            return refuse(responder, 401, "enter first");
        };
        let alone = self.private && !who.may(Permission::Manage);
        let person = responder.take()?;
        let _ = person.set_write_timeout(Some(STUCK));
        if request.method == "GET" && request.path == EVENTS {
            let (door, entry) = (self.door.clone(), entry(request).map(str::to_string));
            let events = board.listen(&who, alone, &request.query);
            thread::spawn(move || {
                streamed(person, events, || {
                    let inside = entry.as_deref().and_then(|entry| door.inside(entry));
                    inside.is_some_and(|person| person == who)
                });
            });
            return Ok(());
        }
        let asked = Asked {
            method: request.method.clone(),
            path: request.path.clone(),
            query: request.query.clone(),
            body: request.body.clone(),
        };
        let range = request.header("range").map(str::to_string);
        thread::spawn(move || {
            let answer = board.answer(&asked, &who, alone);
            ranged::sent(person, &answer, range.as_deref());
        });
        Ok(())
    }
}

pub type Boarded = Arc<dyn Board>;

#[cfg(test)]
pub(crate) mod tests;
