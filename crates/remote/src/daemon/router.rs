use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard};

use json::Value;

use crate::files;
use crate::link::CLOSE;
use crate::value::{kind, number, object, string, text, whole};

struct Agent {
    id: String,
    origin: String,
    title: String,
    workspace: String,
    model: String,
    busy: bool,
    outbox: Sender<String>,
}

struct Phone {
    outbox: Sender<String>,
    open: Option<String>,
}

#[derive(Default)]
struct State {
    home: PathBuf,
    agents: Vec<Agent>,
    phones: HashMap<u64, Phone>,
    next: u64,
    tickets: HashMap<String, u64>,
    workspaces: Vec<String>,
}

#[derive(Clone, Default)]
pub struct Router(Arc<Mutex<State>>);

pub struct Start {
    pub phone: u64,
    pub workspace: String,
    pub ticket: String,
}

fn send(outbox: &Sender<String>, value: &Value) {
    let _ = outbox.send(value.to_json());
}

fn error(text: &str) -> Value {
    object(vec![("type", string("error")), ("text", string(text))])
}

impl State {
    fn agent(&self, id: &str) -> Option<&Agent> {
        self.agents.iter().find(|agent| agent.id == id)
    }

    fn listing(&self) -> Value {
        let sessions = self.agents.iter().map(|agent| {
            object(vec![
                ("id", string(agent.id.as_str())),
                ("title", string(agent.title.as_str())),
                ("workspace", string(agent.workspace.as_str())),
                ("model", string(agent.model.as_str())),
                ("busy", Value::Bool(agent.busy)),
                ("origin", string(agent.origin.as_str())),
            ])
        });
        let workspaces = self.workspaces.iter().map(|path| string(path.as_str()));
        object(vec![
            ("type", string("sessions")),
            ("sessions", Value::Array(sessions.collect())),
            ("workspaces", Value::Array(workspaces.collect())),
        ])
    }

    fn announce(&self) {
        let listing = self.listing();
        for phone in self.phones.values() {
            send(&phone.outbox, &listing);
        }
    }

    fn tell_agent(&self, id: &str, value: &Value) {
        if let Some(agent) = self.agent(id) {
            send(&agent.outbox, value);
        }
    }

    fn open(&mut self, phone: u64, session: &str) {
        let Some(outbox) = self.phones.get(&phone).map(|phone| phone.outbox.clone()) else {
            return;
        };
        if self.agent(session).is_none() {
            send(&outbox, &error("That session is gone; pick another one."));
            return;
        }
        self.leave(phone);
        if let Some(entry) = self.phones.get_mut(&phone) {
            entry.open = Some(session.to_string());
        }
        let join = object(vec![("type", string("join")), ("phone", number(phone))]);
        self.tell_agent(session, &join);
    }

    fn leave(&mut self, phone: u64) {
        let Some(old) = self.phones.get_mut(&phone).and_then(|entry| entry.open.take()) else {
            return;
        };
        let leave = object(vec![("type", string("leave")), ("phone", number(phone))]);
        self.tell_agent(&old, &leave);
    }
}

impl Router {
    pub fn new(home: &Path) -> Router {
        let state = State {
            home: home.to_path_buf(),
            workspaces: files::workspaces(home),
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
        let mut state = self.state();
        state.next += 1;
        let id = state.next;
        send(&outbox, &state.listing());
        state.phones.insert(id, Phone { outbox, open: None });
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
            "open" => state.open(phone, text(body, "session")),
            "start" => return start(&mut state, phone, text(body, "workspace")),
            "end" => {
                let session = text(body, "session");
                let ends = state.agent(session).is_some_and(|agent| agent.origin == "phone");
                if ends {
                    state.tell_agent(session, &object(vec![("type", string("end"))]));
                }
            }
            "send" | "answer" | "reply" | "interrupt" => {
                let open = state.phones.get(&phone).and_then(|entry| entry.open.clone());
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

    pub fn agent_register(&self, hello: &Value, outbox: Sender<String>) -> Result<String, String> {
        let id = text(hello, "id").trim().to_string();
        if id.is_empty() || id.len() > 200 {
            return Err("register with a session id".to_string());
        }
        let mut state = self.state();
        if let Some(old) = state.agents.iter().position(|agent| agent.id == id) {
            let _ = state.agents.remove(old).outbox.send(CLOSE.to_string());
        }
        let origin = if text(hello, "origin") == "phone" { "phone" } else { "terminal" };
        let workspace = text(hello, "workspace").to_string();
        let home = state.home.clone();
        files::remember(&home, &mut state.workspaces, &workspace);
        state.agents.push(Agent {
            id: id.clone(),
            origin: origin.to_string(),
            title: text(hello, "title").to_string(),
            workspace,
            model: text(hello, "model").to_string(),
            busy: false,
            outbox,
        });
        if let Some(phone) = state.tickets.remove(text(hello, "ticket")) {
            let started = object(vec![("type", string("started")), ("session", string(id.as_str()))]);
            self.tell_phone_locked(&state, phone, &started);
            state.open(phone, &id);
        }
        state.announce();
        Ok(id)
    }

    pub fn agent_said(&self, id: &str, message: &Value) {
        let mut state = self.state();
        match kind(message) {
            "meta" => {
                if let Some(agent) = state.agents.iter_mut().find(|agent| agent.id == id) {
                    agent.title = text(message, "title").to_string();
                    agent.model = text(message, "model").to_string();
                    agent.busy = message.get("busy") == Some(&Value::Bool(true));
                }
                state.announce();
            }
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

    pub fn agent_unlink(&self, id: &str) {
        let mut state = self.state();
        state.agents.retain(|agent| agent.id != id);
        let closed = object(vec![("type", string("closed")), ("session", string(id))]);
        for entry in state.phones.values_mut() {
            if entry.open.as_deref() == Some(id) {
                entry.open = None;
                send(&entry.outbox, &closed);
            }
        }
        state.announce();
    }

    pub fn stop(&self) {
        let state = self.state();
        let agents = state.agents.iter().map(|agent| &agent.outbox);
        for outbox in agents.chain(state.phones.values().map(|phone| &phone.outbox)) {
            let _ = outbox.send(CLOSE.to_string());
        }
    }
}

fn start(state: &mut State, phone: u64, workspace: &str) -> Option<Start> {
    let folder = Path::new(workspace);
    if !folder.is_absolute() || !folder.is_dir() {
        let refused = error(&format!("{workspace} is not a folder on this computer; give its full path."));
        if let Some(entry) = state.phones.get(&phone) {
            send(&entry.outbox, &refused);
        }
        return None;
    }
    state.next += 1;
    let ticket = format!("t{}-{}", phone, state.next);
    state.tickets.insert(ticket.clone(), phone);
    Some(Start {
        phone,
        workspace: workspace.to_string(),
        ticket,
    })
}

#[cfg(test)]
mod tests;
