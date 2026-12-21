pub mod client;
mod inbound;
mod proved;
mod relink;
pub mod route;
pub mod viewer;
mod voiced;

use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard};

use json::Value;

use crate::audit::By;
use crate::seat::Seat;
use crate::value::{number, object, string};

pub use client::Origin;

pub const CLOSE: &str = "\u{0}close";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Status {
    pub title: String,
    pub workspace: String,
    pub model: String,
    pub said: String,
    pub outcome: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Phone {
    Joined {
        phone: u64,
        seat: Option<Seat>,
        columns: usize,
        rows: usize,
    },
    Resized {
        phone: u64,
        columns: usize,
        rows: usize,
    },
    Typed {
        phone: u64,
        keys: String,
    },
    Left {
        phone: u64,
    },
    Said {
        text: String,
        by: Option<By>,
    },
    Following {
        phone: u64,
    },
    Replied {
        phone: u64,
        id: u64,
        reply: Value,
    },
    Moded {
        mode: String,
    },
    Cancelled,
}

pub type Reviver = Arc<dyn Fn() -> Result<(), String> + Send + Sync>;

#[derive(Clone)]
struct Joined {
    home: PathBuf,
    origin: Origin,
}

pub type Watcher = Arc<dyn Fn(Phone) + Send + Sync>;

#[derive(Default)]
struct State {
    outbox: Option<Sender<String>>,
    session: String,
    phones: Vec<(u64, bool)>,
    people: Vec<(u64, By)>,
    joined: Option<Joined>,
    generation: u64,
    replaced: bool,
    reviver: Option<Reviver>,
    headless: bool,
    status: Status,
    busy: bool,
    waiting: bool,
    ended: bool,
    watcher: Option<Watcher>,
}

impl State {
    fn follows(&self, phone: u64) -> bool {
        self.phones.iter().any(|(each, _)| *each == phone)
    }

    fn shown(&self) -> &'static str {
        if self.waiting {
            "waiting"
        } else if self.busy {
            "working"
        } else {
            "idle"
        }
    }

    fn meta(&self) {
        if let Some(outbox) = &self.outbox {
            let _ = outbox.send(meta(&self.status, self.shown()).to_json());
        }
    }
}

pub(super) fn meta(status: &Status, shown: &str) -> Value {
    object(vec![
        ("type", string("meta")),
        ("title", string(status.title.as_str())),
        ("workspace", string(status.workspace.as_str())),
        ("model", string(status.model.as_str())),
        ("said", string(status.said.as_str())),
        ("outcome", string(status.outcome.as_str())),
        ("busy", Value::Bool(shown == "working")),
        ("state", string(shown)),
    ])
}

#[derive(Clone, Default)]
pub struct Link(Arc<Mutex<State>>);

impl Link {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn tell(&self, event: Phone) {
        let watcher = self.state().watcher.clone();
        if let Some(watcher) = watcher {
            watcher(event);
        }
    }

    pub fn watch(&self, watcher: Watcher) {
        self.state().watcher = Some(watcher);
    }

    pub fn linked(&self) -> bool {
        self.state().outbox.is_some()
    }

    pub fn session(&self) -> Option<String> {
        let state = self.state();
        state.outbox.as_ref().map(|_| state.session.clone())
    }

    pub fn watchers(&self) -> usize {
        self.state().phones.len()
    }

    pub fn followers(&self) -> usize {
        let state = self.state();
        state.phones.iter().filter(|(_, seated)| !seated).count()
    }

    pub fn person(&self, phone: u64) -> Option<By> {
        let state = self.state();
        let found = state.people.iter().find(|(each, _)| *each == phone);
        found.map(|(_, by)| by.clone())
    }

    pub fn revived_by(&self, reviver: Reviver) {
        self.state().reviver = Some(reviver);
    }

    pub fn rename(&self, session: &str, status: Status) -> bool {
        let mut state = self.state();
        let shown = state.shown();
        let Some(outbox) = state.outbox.clone() else {
            return false;
        };
        let mut line = meta(&status, shown);
        if let Value::Object(fields) = &mut line {
            fields[0].1 = string("renamed");
            fields.push(("id".to_string(), string(session)));
        }
        state.session = session.to_string();
        state.status = status;
        outbox.send(line.to_json()).is_ok()
    }

    pub fn visit(&self, phone: u64, workspace: &str, session: &str) {
        let body = vec![
            ("type", string("visit")),
            ("workspace", string(workspace)),
            ("wanted", string(session)),
        ];
        self.out(phone, object(body));
    }

    pub fn headless(&self) -> bool {
        self.state().headless
    }

    pub fn ended(&self) -> bool {
        self.state().ended
    }

    pub fn busy(&self, busy: bool) {
        let mut state = self.state();
        state.busy = busy;
        state.meta();
    }

    pub fn waiting(&self, waiting: bool) {
        let mut state = self.state();
        state.waiting = waiting;
        state.meta();
    }

    pub fn status(&self, status: Status) {
        let mut state = self.state();
        state.status = status;
        state.meta();
    }

    pub fn screen(&self, phone: u64, frame: &str) {
        let body = object(vec![("type", string("screen")), ("data", string(frame))]);
        self.out(phone, body);
    }

    pub fn event(&self, phone: u64, event: Value) {
        let body = object(vec![("type", string("event")), ("event", event)]);
        self.out(phone, body);
    }

    pub fn connect_to(&self, phone: u64, address: &str) {
        let body = vec![("type", string("connect")), ("address", string(address))];
        self.out(phone, object(body));
    }

    pub fn disconnect(&self, phone: u64) {
        self.out(phone, object(vec![("type", string("disconnect"))]));
    }

    pub fn back(&self, phone: u64) {
        self.out(phone, object(vec![("type", string("back"))]));
    }

    fn out(&self, phone: u64, body: Value) {
        let line = object(vec![
            ("type", string("out")),
            ("to", number(phone)),
            ("body", body),
        ]);
        self.send(&line);
    }

    fn send(&self, line: &Value) {
        if let Some(outbox) = &self.state().outbox {
            let _ = outbox.send(line.to_json());
        }
    }

    pub fn release(&self) {
        self.send(&object(vec![("type", string("release"))]));
    }

    pub fn unlink(&self) {
        self.state().joined = None;
        self.dropped();
    }

    fn dropped(&self) {
        let phones = {
            let mut state = self.state();
            state.generation += 1;
            if let Some(outbox) = state.outbox.take() {
                let _ = outbox.send(CLOSE.to_string());
            }
            state.people.clear();
            std::mem::take(&mut state.phones)
        };
        for (phone, _) in phones {
            self.tell(Phone::Left { phone });
        }
    }
}

#[cfg(test)]
mod tests;
