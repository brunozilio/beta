use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::Sender;

use access::Principal;
use json::Value;

use super::ended::Ended;
use super::team::Owners;
use crate::audit::By;
use crate::daemon::team::Team;
use crate::seat::Seat;
use crate::value::{number, object, string, text, whole};

pub(in crate::daemon) const EVENTS: &str = "events";

pub(super) struct Agent {
    pub(super) id: String,
    pub(super) serial: u64,
    pub(super) origin: String,
    pub(super) title: String,
    pub(super) workspace: String,
    pub(super) model: String,
    pub(super) said: String,
    pub(super) outcome: String,
    pub(super) touched: u64,
    pub(super) busy: bool,
    pub(super) shown: String,
    pub(super) outbox: Sender<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::daemon) enum Sits {
    Here,
    Afar,
    Phone,
}

pub(super) struct Phone {
    pub(super) outbox: Sender<String>,
    pub(super) open: Option<String>,
    pub(super) holds: bool,
    pub(super) principal: Principal,
    pub(super) sits: Sits,
}

impl Phone {
    pub(super) fn local(&self) -> bool {
        self.sits == Sits::Here
    }

    pub(super) fn seated(&self) -> bool {
        self.sits != Sits::Phone
    }

    pub(super) fn by(&self) -> By {
        By {
            who: self.principal.clone(),
            via: if self.seated() { "terminal" } else { "phone" },
        }
    }
}

#[derive(Default)]
pub(super) struct State {
    pub(super) computer: String,
    pub(super) home: PathBuf,
    pub(super) agents: Vec<Agent>,
    pub(super) phones: HashMap<u64, Phone>,
    pub(super) next: u64,
    pub(super) tickets: HashMap<String, u64>,
    pub(super) workspaces: Vec<String>,
    pub(super) ended: Vec<Ended>,
    pub(super) stopping: bool,
    pub(super) team: Team,
    pub(super) owners: Owners,
}

pub(super) fn send(outbox: &Sender<String>, value: &Value) {
    let _ = outbox.send(value.to_json());
}

pub(super) fn closed(session: &str) -> Value {
    object(vec![
        ("type", string("closed")),
        ("session", string(session)),
    ])
}

pub(super) fn error(text: &str) -> Value {
    object(vec![("type", string("error")), ("text", string(text))])
}

impl State {
    pub(super) fn agent(&self, id: &str) -> Option<&Agent> {
        self.agents.iter().find(|agent| agent.id == id)
    }

    pub(super) fn named(&self, serial: u64) -> Option<String> {
        let found = self.agents.iter().find(|agent| agent.serial == serial);
        found.map(|agent| agent.id.clone())
    }

    fn held(&self, session: &str) -> bool {
        let mut viewers = self.phones.values();
        viewers.any(|each| each.holds && each.open.as_deref() == Some(session))
    }

    pub(super) fn own(&mut self, session: &str, phone: u64) {
        let Some(entry) = self.phones.get(&phone).filter(|entry| !entry.local()) else {
            return;
        };
        let (home, person) = (self.home.clone(), entry.principal.id.clone());
        self.owners.set(&home, session, &person);
    }

    pub(super) fn listing(&self, principal: &Principal) -> Value {
        let seen = |id: &str| self.sees(principal, id);
        let agents = self.agents.iter().filter(|agent| seen(&agent.id));
        let sessions = agents.map(|agent| {
            object(vec![
                ("id", string(agent.id.as_str())),
                ("title", string(agent.title.as_str())),
                ("workspace", string(agent.workspace.as_str())),
                ("model", string(agent.model.as_str())),
                ("said", string(agent.said.as_str())),
                ("outcome", string(agent.outcome.as_str())),
                ("touched", number(agent.touched)),
                ("busy", Value::Bool(agent.busy)),
                ("state", string(agent.shown.as_str())),
                ("origin", string(agent.origin.as_str())),
                ("held", Value::Bool(self.held(&agent.id))),
            ])
        });
        let workspaces = match self.limited(principal) {
            true => self.team.offered(),
            false => self.workspaces.clone(),
        };
        let workspaces = workspaces.into_iter().map(string);
        let ended = self.ended.iter().filter(|each| seen(&each.id));
        let ended = ended.map(Ended::value);
        object(vec![
            ("type", string("sessions")),
            ("computer", string(self.computer.as_str())),
            ("sessions", Value::Array(sessions.collect())),
            ("ended", Value::Array(ended.collect())),
            ("workspaces", Value::Array(workspaces.collect())),
        ])
    }

    pub(super) fn announce(&self) {
        for phone in self.phones.values() {
            send(&phone.outbox, &self.listing(&phone.principal));
        }
    }

    pub(super) fn tell_agent(&self, id: &str, value: &Value) {
        if let Some(agent) = self.agent(id) {
            send(&agent.outbox, value);
        }
    }

    pub(super) fn open(&mut self, phone: u64, body: &Value) {
        let session = text(body, "session");
        let found = self.phones.get(&phone);
        let Some((outbox, seated)) = found.map(|each| (each.outbox.clone(), each.seated())) else {
            return;
        };
        if self.agent(session).is_none() {
            send(&outbox, &error("That session is gone; pick another one."));
            return;
        }
        self.leave(phone);
        let seat = body.get("seat").and_then(Seat::read).filter(|_| seated);
        if let Some(entry) = self.phones.get_mut(&phone) {
            entry.open = Some(session.to_string());
            entry.holds = seat.as_ref().is_some_and(|seat| seat.holds);
        }
        let mut join = vec![("type", string("join")), ("phone", number(phone))];
        if let Some(entry) = self.phones.get(&phone) {
            join.push(("by", entry.by().value()));
        }
        for field in ["columns", "rows"] {
            if let Some(size) = whole(body, field) {
                join.push((field, number(size)));
            }
        }
        if seated {
            join.push(("seat", seat.unwrap_or_default().value()));
        }
        if text(body, "form") == EVENTS {
            join.push(("form", string(EVENTS)));
        }
        let join = object(join);
        self.tell_agent(session, &join);
    }

    pub(super) fn release(&mut self, session: &str) {
        let watching = self
            .phones
            .iter()
            .filter(|(_, entry)| !entry.seated() && entry.open.as_deref() == Some(session));
        let phones: Vec<u64> = watching.map(|(phone, _)| *phone).collect();
        let closed = closed(session);
        for phone in phones {
            self.leave(phone);
            if let Some(entry) = self.phones.get(&phone) {
                send(&entry.outbox, &closed);
            }
        }
    }

    pub(super) fn leave(&mut self, phone: u64) {
        let Some(old) = self
            .phones
            .get_mut(&phone)
            .and_then(|entry| entry.open.take())
        else {
            return;
        };
        let leave = object(vec![("type", string("leave")), ("phone", number(phone))]);
        self.tell_agent(&old, &leave);
    }
}
