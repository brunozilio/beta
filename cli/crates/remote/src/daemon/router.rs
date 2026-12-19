use std::path::Path;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard};

use json::Value;

use crate::files;
use crate::link::CLOSE;
use crate::value::{kind, number, object, string, text, whole};

mod ended;
mod renamed;
mod start;
mod state;

use ended::Ended;
pub(super) use ended::now;
pub(super) use start::environment;
use state::{Agent, Phone, State, error, send};

#[derive(Clone, Default)]
pub struct Router(Arc<Mutex<State>>);

pub struct Start {
    pub phone: u64,
    pub workspace: String,
    pub ticket: String,
    pub resume: String,
    pub prompt: String,
    pub environment: Vec<(String, String)>,
}

impl Router {
    pub fn new(home: &Path, computer: &str) -> Router {
        let state = State {
            home: home.to_path_buf(),
            computer: computer.to_string(),
            workspaces: files::workspaces(home),
            ended: ended::load(home),
            ..State::default()
        };
        Router(Arc::new(Mutex::new(state)))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn phone_link(&self, outbox: Sender<String>) -> u64 {
        self.link(outbox, false)
    }

    pub fn viewer_link(&self, outbox: Sender<String>) -> u64 {
        self.link(outbox, true)
    }

    fn link(&self, outbox: Sender<String>, local: bool) -> u64 {
        let mut state = self.state();
        state.next += 1;
        let id = state.next;
        if !local {
            files::pair(&state.home);
        }
        send(&outbox, &state.listing());
        let phone = Phone {
            outbox,
            open: None,
            local,
        };
        state.phones.insert(id, phone);
        id
    }

    pub fn phone_unlink(&self, phone: u64) {
        let mut state = self.state();
        state.leave(phone);
        state.phones.remove(&phone);
        state.tickets.retain(|_, waiting| *waiting != phone);
    }

    pub fn phone_said(&self, phone: u64, body: &Value) -> Option<Start> {
        let mut state = self.state();
        match kind(body) {
            "open" => state.open(phone, body),
            "close" => state.leave(phone),
            "start" => return start::start(&mut state, phone, body),
            "say" => start::say(&state, phone, body),
            "forget" => {
                let home = state.home.clone();
                if ended::remove(&home, &mut state.ended, text(body, "session")) {
                    state.announce();
                }
            }
            "end" => {
                let session = text(body, "session");
                let ends = state
                    .agent(session)
                    .is_some_and(|agent| agent.origin == "phone");
                if ends {
                    state.tell_agent(session, &object(vec![("type", string("end"))]));
                }
            }
            "keys" | "size" => {
                let open = state
                    .phones
                    .get(&phone)
                    .and_then(|entry| entry.open.clone());
                let message = object(vec![
                    ("type", string("in")),
                    ("phone", number(phone)),
                    ("body", body.clone()),
                ]);
                match open {
                    Some(session) => state.tell_agent(&session, &message),
                    None => self.tell_phone_locked(&state, phone, &error("Open a session first.")),
                }
            }
            _ => {}
        }
        None
    }

    fn tell_phone_locked(&self, state: &State, phone: u64, value: &Value) {
        if let Some(entry) = state.phones.get(&phone) {
            send(&entry.outbox, value);
        }
    }

    pub fn tell_phone(&self, phone: u64, value: &Value) {
        let state = self.state();
        self.tell_phone_locked(&state, phone, value);
    }

    pub fn agent_register(&self, hello: &Value, outbox: Sender<String>) -> Result<u64, String> {
        let id = text(hello, "id").trim().to_string();
        if id.is_empty() || id.len() > 200 {
            return Err("register with a session id".to_string());
        }
        let mut state = self.state();
        if let Some(old) = state.agents.iter().position(|agent| agent.id == id) {
            let old = state.agents.remove(old).outbox;
            send(&old, &object(vec![("type", string("replaced"))]));
            let _ = old.send(CLOSE.to_string());
        }
        let origin = if text(hello, "origin") == "phone" {
            "phone"
        } else {
            "terminal"
        };
        let workspace = text(hello, "workspace").to_string();
        let home = state.home.clone();
        files::remember(&home, &mut state.workspaces, &workspace);
        ended::remove(&home, &mut state.ended, &id);
        state.next += 1;
        let serial = state.next;
        state.agents.push(Agent {
            id: id.clone(),
            serial,
            origin: origin.to_string(),
            title: text(hello, "title").to_string(),
            workspace,
            model: text(hello, "model").to_string(),
            said: text(hello, "said").to_string(),
            outcome: text(hello, "outcome").to_string(),
            touched: now(),
            busy: false,
            shown: "idle".to_string(),
            outbox,
        });
        if let Some(phone) = state.tickets.remove(text(hello, "ticket")) {
            let started = object(vec![
                ("type", string("started")),
                ("session", string(id.as_str())),
            ]);
            self.tell_phone_locked(&state, phone, &started);
        }
        state.announce();
        Ok(serial)
    }

    pub fn agent_said(&self, serial: u64, message: &Value) {
        if kind(message) == "renamed" {
            return self.renamed(serial, message);
        }
        let mut state = self.state();
        let Some(id) = state.named(serial) else {
            return;
        };
        let id = id.as_str();
        match kind(message) {
            "meta" => {
                if let Some(agent) = state.agents.iter_mut().find(|agent| agent.id == id) {
                    meta(agent, message);
                }
                state.announce();
            }
            "release" => state.release(id),
            "out" => {
                let Some(Value::Object(fields)) = message.get("body") else {
                    return;
                };
                let mut fields = fields.clone();
                fields.push(("session".to_string(), string(id)));
                let body = Value::Object(fields);
                let to = whole(message, "to");
                let watching = state.phones.iter().filter(|(phone, entry)| {
                    entry.open.as_deref() == Some(id) && to.is_none_or(|to| to == **phone)
                });
                for (_, entry) in watching {
                    send(&entry.outbox, &body);
                }
            }
            _ => {}
        }
    }

    pub fn agent_unlink(&self, serial: u64) {
        let mut state = self.state();
        let Some(at) = state.agents.iter().position(|each| each.serial == serial) else {
            return;
        };
        let gone = state.agents.remove(at);
        let id = gone.id.as_str();
        let record = Ended::of(&gone);
        if let Some(record) = record.filter(|_| !state.stopping) {
            let home = state.home.clone();
            ended::add(&home, &mut state.ended, record);
        }
        let closed = object(vec![("type", string("closed")), ("session", string(id))]);
        for entry in state.phones.values_mut() {
            if entry.open.as_deref() == Some(id) {
                entry.open = None;
                send(&entry.outbox, &closed);
            }
        }
        state.announce();
    }

    pub fn linked(&self) -> bool {
        let state = self.state();
        !state.agents.is_empty() || !state.phones.is_empty()
    }

    pub fn sessions(&self) -> usize {
        self.state().agents.len()
    }

    pub fn end_all(&self) {
        let state = self.state();
        let end = object(vec![("type", string("end"))]);
        for agent in &state.agents {
            send(&agent.outbox, &end);
        }
    }

    pub fn drop_phones(&self) {
        let mut state = self.state();
        let remote = state.phones.iter().filter(|(_, entry)| !entry.local);
        let phones: Vec<u64> = remote.map(|(phone, _)| *phone).collect();
        for phone in phones.iter().copied() {
            state.leave(phone);
            if let Some(entry) = state.phones.remove(&phone) {
                let _ = entry.outbox.send(CLOSE.to_string());
            }
        }
        state.tickets.retain(|_, waiting| !phones.contains(waiting));
    }

    pub fn stop(&self) {
        let mut state = self.state();
        state.stopping = true;
        let agents = state.agents.iter().map(|agent| &agent.outbox);
        for outbox in agents.chain(state.phones.values().map(|phone| &phone.outbox)) {
            let _ = outbox.send(CLOSE.to_string());
        }
    }
}

fn meta(agent: &mut Agent, message: &Value) {
    let shown = match text(message, "state") {
        "waiting" => "waiting",
        "working" => "working",
        _ => "idle",
    };
    let said = text(message, "said");
    if agent.shown != shown || agent.said != said {
        agent.touched = now();
    }
    agent.title = text(message, "title").to_string();
    agent.model = text(message, "model").to_string();
    agent.said = said.to_string();
    agent.outcome = text(message, "outcome").to_string();
    agent.busy = message.get("busy") == Some(&Value::Bool(true));
    agent.shown = shown.to_string();
}

#[cfg(test)]
mod tests;
