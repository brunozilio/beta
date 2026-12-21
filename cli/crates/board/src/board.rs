use crate::accounts::Accounts;
use crate::acts::{self, Noted};
use crate::card::Card;
use crate::company::Company;
use crate::console::{self, Console};
use crate::flow::Flow;
use crate::github;
use crate::hub::Hub;
use crate::mine::Mine;
use crate::owners::Owner;
use crate::page::page;
use crate::people::Person;
use crate::routes::{Call, Refused, refuse};
use crate::settings::{Jira, Settings};
use crate::showing::Showing;
use crate::spaces::Spaces;
use crate::store::{Listeners, Writer};
use crate::taskcalls::failed;
use access::People;
use json::Value;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;

const ID: usize = 36;
const CONTENT: &str = "application/json;charset=utf-8";

pub struct Asked<'a> {
    pub method: &'a str,
    pub path: &'a str,
    pub query: &'a str,
    pub body: &'a [u8],
}

pub struct Reply {
    pub status: u16,
    pub kind: &'static str,
    pub body: Vec<u8>,
}

#[derive(Default)]
pub(crate) struct Connected {
    jira: Option<Jira>,
    names: (String, String),
}

pub struct Board {
    pub(crate) flow: Arc<Flow>,
    pub(crate) console: Arc<Console>,
    pub(crate) spaces: Spaces,
    pub(crate) accounts: Arc<Accounts>,
    pub(crate) mine: Arc<Mine>,
    pub(crate) hub: Arc<Hub>,
    pub(crate) workspace: PathBuf,
    pub(crate) connected: Arc<Mutex<Connected>>,
    pub(crate) listeners: Listeners,
    pub(crate) noted: Noted,
    pub(crate) people: Arc<dyn People>,
    pub(crate) writers: Mutex<Vec<Writer>>,
    pub(crate) stopping: Mutex<Option<Sender<()>>>,
    pub(crate) company: OnceLock<Arc<dyn Company>>,
}

fn route(method: &str, path: &str) -> Option<(String, String)> {
    for what in ["cards", "projects"] {
        let Some(rest) = path.strip_prefix(&format!("/api/{what}/")) else {
            continue;
        };
        let id = rest.get(..ID)?;
        let plain =
            |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte) || byte == b'-';
        let after = &rest[ID..];
        let action = after.strip_prefix('/');
        let named = action.is_some_and(|action| {
            !action.is_empty() && action.bytes().all(|byte| byte.is_ascii_lowercase())
        });
        if !id.bytes().all(plain) || !(after.is_empty() || named) {
            return None;
        }
        return Some((format!("{method} /api/{what}/:id{after}"), id.to_string()));
    }
    Some((format!("{method} {path}"), String::new()))
}

const ROUTES: [&str; 73] = [
    "GET /api/github",
    "POST /api/github",
    "POST /api/github/cancel",
    "DELETE /api/github",
    "GET /api/github/repos",
    "POST /api/github/clone",
    "GET /api/mine",
    "POST /api/mine",
    "POST /api/mine/dialog",
    "POST /api/mine/stop",
    "GET /api/permissions",
    "PUT /api/permissions",
    "GET /api/words",
    "GET /api/state",
    "GET /api/accounts",
    "GET /api/audit",
    "POST /api/cards",
    "POST /api/console",
    "POST /api/console/dialog",
    "POST /api/console/stop",
    "DELETE /api/console",
    "POST /api/jira/sync",
    "GET /api/spaces",
    "POST /api/folders/look",
    "GET /api/folders",
    "POST /api/projects",
    "PUT /api/projects/:id",
    "DELETE /api/projects/:id",
    "PUT /api/jira/query",
    "PATCH /api/cards/:id",
    "DELETE /api/cards/:id",
    "POST /api/cards/:id/start",
    "POST /api/cards/:id/plan",
    "POST /api/cards/:id/message",
    "POST /api/cards/:id/stop",
    "POST /api/cards/:id/answer",
    "POST /api/cards/:id/dialog",
    "POST /api/cards/:id/move",
    "POST /api/cards/:id/deliver",
    "GET /api/cards/:id/rewind",
    "POST /api/cards/:id/rewind",
    "GET /api/cards/:id/diff",
    "GET /api/cards/:id/files",
    "GET /api/people",
    "PUT /api/people",
    "POST /api/people",
    "POST /api/cards/:id/queued",
    "DELETE /api/cards/:id/queued",
    "GET /api/cards/:id/lines",
    "POST /api/cards/:id/merge",
    "GET /api/inbox",
    "POST /api/inbox/read",
    "POST /api/inbox/snooze",
    "GET /api/profile",
    "PUT /api/profile",
    "GET /api/profile/photo",
    "PUT /api/profile/photo",
    "DELETE /api/profile/photo",
    "PUT /api/squad",
    "PUT /api/cards/:id/brief",
    "PUT /api/profile/email",
    "GET /api/squad/files",
    "GET /api/company",
    "PUT /api/company",
    "POST /api/company/token",
    "POST /api/company/test",
    "POST /api/cards/:id/threads",
    "POST /api/cards/:id/comments",
    "PATCH /api/cards/:id/comments",
    "DELETE /api/cards/:id/comments",
    "POST /api/cards/:id/reactions",
    "POST /api/cards/:id/resolve",
    "POST /api/cards/:id/notes",
];

impl Board {
    pub(crate) fn settings(&self) -> Settings {
        self.flow.delivery.settings(&self.flow)
    }

    pub(crate) fn connect(&self, jira: Option<Jira>) {
        let held = Arc::clone(&self.connected);
        held.lock().unwrap_or_else(PoisonError::into_inner).jira = jira.clone();
        let flow = self.flow.clone();
        thread::spawn(move || {
            let person = jira.map(|jira| flow.delivery.tracker.me(&jira));
            let person = person.map(|said| said.unwrap_or_else(|why| format!("error: {why}")));
            let names = (person.unwrap_or_default(), github::account(&flow.programs));
            held.lock().unwrap_or_else(PoisonError::into_inner).names = names;
        });
    }

    pub(crate) fn connected(&self, settings: &Settings) -> (String, String) {
        let (same, names) = {
            let held = self.connected.lock();
            let held = held.unwrap_or_else(PoisonError::into_inner);
            (held.jira == settings.jira, held.names.clone())
        };
        if !same {
            self.connect(settings.jira.clone());
        }
        names
    }

    pub fn answer(&self, asked: &Asked, person: &Person) -> Reply {
        if !asked.path.starts_with("/api/") {
            let (kind, bytes) = page(asked.path);
            return Reply {
                status: 200,
                kind,
                body: bytes.to_vec(),
            };
        }
        if let Some(reply) = self.pictured(asked, person) {
            return reply;
        }
        let (status, told) = match self.told(asked, person) {
            Ok(told) => (200, told),
            Err(Refused(status, why)) => (status, failed(&why)),
        };
        let shown = Showing::asked(asked.query).shown(told);
        Reply {
            status,
            kind: CONTENT,
            body: shown.to_json().into_bytes(),
        }
    }

    fn told(&self, asked: &Asked, person: &Person) -> Result<Value, Refused> {
        let found = route(asked.method, asked.path);
        let found = found.filter(|(route, _)| ROUTES.contains(&route.as_str()));
        let (route, id) = found.ok_or_else(|| refuse(404, "no such route"))?;
        self.flow.roster.meet(person);
        let body = json::parse(&String::from_utf8_lossy(asked.body));
        let call = Call {
            route: &route,
            id: &id,
            query: asked.query,
            body: body.unwrap_or(Value::Null),
            person,
        };
        let card = match call.route {
            route if route.contains("/api/console") => {
                Some(self.console.card(&self.settings().effort))
            }
            "POST /api/mine/dialog" => self.own_card(person),
            _ => self.flow.store.get(&id),
        };
        let act = acts::of(&call, card.as_ref());
        let outcome = match person.may(&route) {
            true => {
                self.acting(&call, card.as_ref());
                self.call(&call)
            }
            false => {
                let why = "your role on this server does not allow that; ask whoever manages it";
                Err(refuse(403, why))
            }
        };
        let peeked = || matches!(outcome, Err(Refused(403, _))).then(acts::look);
        if let Some(act) = act.or_else(peeked) {
            acts::noted(&self.noted, person, act, &outcome);
        }
        outcome
    }

    fn own_card(&self, person: &Person) -> Option<Card> {
        let console = self.mine.of(&Owner::from(person)).ok()?;
        Some(console.card("medium"))
    }

    fn acting(&self, call: &Call, card: Option<&Card>) {
        if call.route.starts_with("GET ") {
            return;
        }
        if call.route.contains("/api/mine") {
            if let Ok(console) = self.mine.of(&Owner::from(call.person)) {
                console.runner.acting(console::ID, call.person);
            }
        } else if call.route.contains("/api/console") {
            self.console.runner.acting(console::ID, call.person);
        } else if card.is_some_and(|card| call.person.sees(card)) {
            self.flow.runner.acting(call.id, call.person);
        }
    }

    pub fn stop(&self) {
        let mut stopping = self.stopping.lock().unwrap_or_else(PoisonError::into_inner);
        if stopping.take().is_none() {
            return;
        }
        self.flow.runner.stop();
        self.console.close();
        self.mine.close();
        self.flow.store.close();
        self.listeners.close();
        self.listeners.close();
        let mut writers = self.writers.lock().unwrap_or_else(PoisonError::into_inner);
        for writer in writers.drain(..) {
            let _ = writer.join();
        }
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests;
