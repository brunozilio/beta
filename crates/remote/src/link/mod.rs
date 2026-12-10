pub mod client;
mod inbound;

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use json::Value;
use sdk::front::Request;
use sdk::{Answer, Question, Show};

use crate::events::{self, Calls};
use crate::value::{number, object, string};

pub use client::Origin;

pub const CLOSE: &str = "\u{0}close";
const KEPT_EVENTS: usize = 4000;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Status {
    pub title: String,
    pub workspace: String,
    pub model: String,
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
    status: Status,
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

impl State {
    fn send(&self, to: Option<u64>, body: Value) {
        let Some(outbox) = &self.outbox else {
            return;
        };
        let to = to.map_or(Value::Null, number);
        let line = object(vec![("type", string("out")), ("to", to), ("body", body)]);
        let _ = outbox.send(line.to_json());
    }

    fn meta(&self) {
        let Some(outbox) = &self.outbox else {
            return;
        };
        let _ = outbox.send(meta(&self.status, self.busy).to_json());
    }

    fn reachable(&self) -> bool {
        self.outbox.is_some() && (self.watchers > 0 || self.headless)
    }

    fn hello(&self) -> Value {
        let status = &self.status;
        let pending = self.pending.iter().map(|(_, message)| message.clone());
        object(vec![
            ("type", string("hello")),
            ("name", string(folder_name(&status.workspace))),
            ("workspace", string(status.workspace.as_str())),
            ("title", string(status.title.as_str())),
            ("model", string(status.model.as_str())),
            ("mode", string(status.mode.as_str())),
            ("context", number(status.context)),
            ("busy", Value::Bool(self.busy)),
            ("items", Value::Array(self.history.clone())),
            ("pending", Value::Array(pending.collect())),
        ])
    }
}

fn folder_name(path: &str) -> &str {
    path.rsplit('/').find(|part| !part.is_empty()).unwrap_or(path)
}

fn meta(status: &Status, busy: bool) -> Value {
    object(vec![
        ("type", string("meta")),
        ("title", string(status.title.as_str())),
        ("workspace", string(status.workspace.as_str())),
        ("model", string(status.model.as_str())),
        ("busy", Value::Bool(busy)),
    ])
}

impl Link {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn record(&self, event: Value) {
        let mut state = self.state();
        state.send(None, object(vec![("type", string("event")), ("event", event.clone())]));
        events::merge(&mut state.history, event);
        let over = state.history.len().saturating_sub(KEPT_EVENTS);
        state.history.drain(..over);
    }

    pub fn linked(&self) -> bool {
        self.state().outbox.is_some()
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

    pub fn busy(&self, busy: bool) {
        if busy {
            self.0.interrupt.store(false, Ordering::SeqCst);
        }
        let mut state = self.state();
        state.busy = busy;
        state.send(None, object(vec![("type", string("busy")), ("busy", Value::Bool(busy))]));
        state.meta();
    }

    pub fn status(&self, status: Status) {
        let mut state = self.state();
        state.status = status;
        let shown = &state.status;
        let body = object(vec![
            ("type", string("status")),
            ("title", string(shown.title.as_str())),
            ("model", string(shown.model.as_str())),
            ("mode", string(shown.mode.as_str())),
            ("context", number(shown.context)),
        ]);
        state.send(None, body);
        state.meta();
    }

    pub fn interrupted(&self) -> bool {
        self.0.interrupt.load(Ordering::SeqCst)
    }

    fn open(&self, build: impl FnOnce(u64) -> Value) -> Option<u64> {
        let mut state = self.state();
        if !state.reachable() {
            return None;
        }
        state.next += 1;
        let id = state.next;
        let message = build(id);
        state.send(None, message.clone());
        state.pending.push((id, message));
        Some(id)
    }

    pub fn approve(&self, request: &Request) -> Option<u64> {
        self.open(|id| {
            object(vec![
                ("type", string("approve")),
                ("id", number(id)),
                ("tool", string(request.tool)),
                ("args", request.args.clone()),
                ("preview", request.preview.map_or(Value::Null, string)),
            ])
        })
    }

    pub fn ask(&self, question: &Question) -> Option<u64> {
        let choices = question.choices.iter().map(|(label, hint)| {
            object(vec![("label", string(label.as_str())), ("hint", string(hint.as_str()))])
        });
        let choices = Value::Array(choices.collect());
        self.open(|id| {
            object(vec![
                ("type", string("ask")),
                ("id", number(id)),
                ("text", string(question.text)),
                ("choices", choices),
                ("multi", Value::Bool(question.multi)),
            ])
        })
    }

    pub fn answer(&self, id: u64) -> Option<Answer> {
        self.state().answers.get(&id).map(inbound::answer_of)
    }

    pub fn reply(&self, id: u64) -> Option<Option<Vec<String>>> {
        self.state().answers.get(&id).map(inbound::reply_of)
    }

    fn wait<T>(&self, mut ready: impl FnMut(&mut State) -> Option<T>, gone: T) -> T {
        let mut state = self.state();
        loop {
            if let Some(found) = ready(&mut state) {
                return found;
            }
            if state.ended || state.outbox.is_none() {
                return gone;
            }
            state = self
                .0
                .changed
                .wait(state)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }

    pub fn wait_answer(&self, id: u64) -> Answer {
        self.wait(|state| state.answers.get(&id).map(inbound::answer_of), Answer::No)
    }

    pub fn wait_reply(&self, id: u64) -> Option<Vec<String>> {
        self.wait(|state| state.answers.get(&id).map(inbound::reply_of), None)
    }

    pub fn settle(&self, id: u64) {
        let mut state = self.state();
        state.pending.retain(|(open, _)| *open != id);
        state.answers.remove(&id);
        state.send(None, object(vec![("type", string("settled")), ("id", number(id))]));
    }

    pub fn take(&self) -> Option<String> {
        self.state().inbox.pop_front()
    }

    pub fn wait_message(&self) -> Option<String> {
        self.wait(|state| state.inbox.pop_front().map(Some), None)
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
