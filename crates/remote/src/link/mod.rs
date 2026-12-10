pub mod client;
mod console;
mod inbound;
mod requests;
mod state;

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use json::Value;
use sdk::Show;

use crate::events::{self, Calls};
use crate::value::{object, string};

pub use client::Origin;
pub use console::Input;
use state::meta;

pub const CLOSE: &str = "\u{0}close";
const KEPT_EVENTS: usize = 4000;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Status {
    pub title: String,
    pub workspace: String,
    pub model: String,
    pub effort: String,
    pub mode: String,
    pub context: u64,
}

#[derive(Default)]
struct State {
    outbox: Option<Sender<String>>,
    session: String,
    watchers: usize,
    headless: bool,
    history: Vec<Value>,
    calls: Calls,
    next: u64,
    pending: Vec<(u64, Value)>,
    answers: HashMap<u64, Value>,
    inbox: VecDeque<String>,
    stopped: Vec<String>,
    status: Status,
    menu: Option<Value>,
    commanding: bool,
    modes: Vec<String>,
    mode: Option<Arc<AtomicUsize>>,
    busy: bool,
    ended: bool,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    interrupt: AtomicBool,
}

#[derive(Clone, Default)]
pub struct Link(Arc<Shared>);

impl Link {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn record(&self, event: Value) {
        let mut state = self.state();
        state.send(
            None,
            object(vec![("type", string("event")), ("event", event.clone())]),
        );
        events::merge(&mut state.history, event);
        let over = state.history.len().saturating_sub(KEPT_EVENTS);
        state.history.drain(..over);
    }

    pub fn linked(&self) -> bool {
        self.state().outbox.is_some()
    }

    pub fn watchers(&self) -> usize {
        self.state().watchers
    }

    pub fn headless(&self) -> bool {
        self.state().headless
    }

    pub fn session(&self) -> String {
        self.state().session.clone()
    }

    pub fn seed(&self, history: Vec<Value>) {
        self.state().history = history;
    }

    pub fn show(&self, show: &Show) {
        let event = self.state().calls.event(show);
        if let Some(event) = event {
            self.record(event);
        }
    }

    pub fn said(&self, text: &str) {
        self.record(events::user(text));
    }

    pub fn note(&self, text: &str) {
        self.record(events::note(text));
    }

    pub fn menu(
        &self,
        commands: &[(String, String)],
        arguments: &[(String, Vec<(String, String)>)],
    ) {
        let mut state = self.state();
        let menu = state::menu(commands, arguments);
        let mut body = vec![("type", string("menu"))];
        if let Value::Object(fields) = &menu {
            for (key, value) in fields {
                body.push((key.as_str(), value.clone()));
            }
        }
        let body = object(body);
        state.send(None, body);
        state.menu = Some(menu);
    }

    pub fn error(&self, text: &str) {
        self.record(object(vec![
            ("kind", string("error")),
            ("text", string(text)),
        ]));
    }

    pub fn busy(&self, busy: bool) {
        if busy {
            self.0.interrupt.store(false, Ordering::SeqCst);
        }
        let mut state = self.state();
        state.busy = busy;
        state.send(
            None,
            object(vec![("type", string("busy")), ("busy", Value::Bool(busy))]),
        );
        state.meta();
    }

    pub fn status(&self, status: Status) {
        let mut state = self.state();
        state.status = status;
        let body = state.status_message();
        state.send(None, body);
        state.meta();
    }

    pub fn interrupted(&self) -> bool {
        self.0.interrupt.load(Ordering::SeqCst)
    }

    pub fn stopped(&self, agent: &str) -> bool {
        self.state().stopped.iter().any(|each| each == agent)
    }

    pub fn release(&self, agent: &str) -> bool {
        let mut state = self.state();
        let before = state.stopped.len();
        state.stopped.retain(|each| each != agent);
        state.stopped.len() != before
    }

    pub fn take(&self) -> Option<String> {
        let taken = {
            let mut state = self.state();
            let taken = state.inbox.pop_front();
            state.commanding |= taken.is_some();
            taken
        };
        if taken.is_some() {
            self.queued();
        }
        taken
    }

    pub fn wait_message(&self) -> Option<String> {
        let ready = |state: &mut State| (!state.inbox.is_empty()).then_some(Some(()));
        self.wait(ready, None)?;
        self.take()
    }

    pub fn unlink(&self) {
        let mut state = self.state();
        if let Some(outbox) = state.outbox.take() {
            let _ = outbox.send(CLOSE.to_string());
        }
        state.watchers = 0;
        self.0.changed.notify_all();
    }
}

#[cfg(test)]
mod tests;
