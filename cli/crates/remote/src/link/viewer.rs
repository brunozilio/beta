use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

use json::Value;

use super::client::dial;
use super::route::Route;
use crate::roles::Role;
use crate::seat::Seat;
use crate::value::{kind, number, object, string, text, whole};

const START_WAIT: Duration = Duration::from_secs(20);
const LIST_WAIT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listed {
    pub id: String,
    pub title: String,
    pub workspace: String,
    pub state: String,
    pub origin: String,
    pub said: String,
    pub outcome: String,
    pub touched: u64,
    pub ended: bool,
    pub held: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seen {
    Screen(String),
    Sessions(Vec<Listed>),
    Back,
    Visit { workspace: String, session: String },
    Moved(String),
    Closed,
    Lost,
    Problem(String),
    Quiet,
}

pub struct Task<'a> {
    pub workspace: &'a str,
    pub resume: &'a str,
    pub prompt: &'a str,
    pub held: bool,
}

pub struct Viewer {
    route: Box<dyn Route>,
    inbox: Receiver<Value>,
    open: String,
    environment: Vec<(String, String)>,
}

fn entry(session: &Value, ended: bool) -> Listed {
    let touched = if ended { "at" } else { "touched" };
    Listed {
        id: text(session, "id").to_string(),
        title: text(session, "title").to_string(),
        workspace: text(session, "workspace").to_string(),
        state: if ended {
            "ended"
        } else {
            text(session, "state")
        }
        .to_string(),
        origin: text(session, "origin").to_string(),
        said: text(session, "said").to_string(),
        outcome: text(session, "outcome").to_string(),
        touched: whole(session, touched).unwrap_or(0),
        ended,
        held: session.get("held") == Some(&Value::Bool(true)),
    }
}

fn listed(value: &Value) -> Vec<Listed> {
    let part = |key: &str, ended: bool| {
        let list = value.get(key).and_then(Value::as_array).unwrap_or_default();
        list.iter()
            .map(|session| entry(session, ended))
            .collect::<Vec<_>>()
    };
    let mut all = part("sessions", false);
    all.extend(part("ended", true));
    all
}

pub(crate) fn carried(environment: &[(String, String)]) -> Value {
    let pairs = environment
        .iter()
        .map(|(name, value)| (name.clone(), string(value.as_str())));
    Value::Object(pairs.collect())
}

impl Viewer {
    pub fn connect(home: &Path) -> Result<Viewer, String> {
        let socket = dial(home)?;
        let key = Role::Viewer.held(home)?;
        let hello = object(vec![("type", string("view")), ("key", string(key))]);
        let reading = socket
            .try_clone()
            .map_err(|e| format!("cannot keep the daemon link: {e}"))?;
        let viewer = Viewer::over(Box::new(socket), BufReader::new(reading));
        viewer.send(&hello)?;
        Ok(viewer)
    }

    pub(super) fn over(
        route: Box<dyn Route>,
        reading: BufReader<impl Read + Send + 'static>,
    ) -> Viewer {
        let (outbox, inbox) = channel();
        thread::spawn(move || {
            for line in reading.lines().map_while(Result::ok) {
                let parsed = json::parse(&line).unwrap_or(Value::Null);
                if outbox.send(parsed).is_err() {
                    return;
                }
            }
        });
        Viewer {
            route,
            inbox,
            open: String::new(),
            environment: Vec::new(),
        }
    }

    pub fn carrying(mut self, environment: Vec<(String, String)>) -> Viewer {
        self.environment = environment;
        self
    }

    fn send(&self, value: &Value) -> Result<(), String> {
        self.route
            .send(&value.to_json())
            .map_err(|e| format!("the daemon closed the connection: {e}"))
    }

    fn wait(&self, wanted: &str, within: Duration) -> Result<Value, String> {
        let start = Instant::now();
        loop {
            let left = within.saturating_sub(start.elapsed());
            let value = match self.inbox.recv_timeout(left) {
                Ok(value) => value,
                Err(RecvTimeoutError::Timeout) => {
                    return Err(format!("the daemon did not answer within {within:?}"));
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return Err("the daemon closed the connection".to_string());
                }
            };
            match kind(&value) {
                found if found == wanted => return Ok(value),
                "error" => return Err(text(&value, "text").to_string()),
                _ => {}
            }
        }
    }

    pub fn sessions(&self) -> Result<Vec<Listed>, String> {
        let all = self.everything()?;
        Ok(all.into_iter().filter(|each| !each.ended).collect())
    }

    pub fn everything(&self) -> Result<Vec<Listed>, String> {
        Ok(listed(&self.wait("sessions", LIST_WAIT)?))
    }

    pub fn reopen(&self, workspace: &str, session: &str) -> Result<String, String> {
        self.start(&Task {
            workspace,
            resume: session,
            prompt: "",
            held: false,
        })?;
        self.started()
    }

    pub fn start(&self, task: &Task) -> Result<(), String> {
        self.send(&object(vec![
            ("type", string("start")),
            ("workspace", string(task.workspace)),
            ("resume", string(task.resume)),
            ("prompt", string(task.prompt)),
            ("held", Value::Bool(task.held)),
            ("environment", carried(&self.environment)),
        ]))
    }

    pub fn started(&self) -> Result<String, String> {
        let started = self.wait("started", START_WAIT)?;
        Ok(text(&started, "session").to_string())
    }

    pub fn trust(&self) -> Result<(), String> {
        self.send(&object(vec![("type", string("trust"))]))
    }

    pub fn say(&self, session: &str, said: &str) -> Result<(), String> {
        self.send(&object(vec![
            ("type", string("say")),
            ("session", string(session)),
            ("text", string(said)),
        ]))
    }

    pub fn end(&self, session: &str) -> Result<(), String> {
        self.about("end", session)
    }

    pub fn forget(&self, session: &str) -> Result<(), String> {
        self.about("forget", session)
    }

    fn about(&self, kind: &str, session: &str) -> Result<(), String> {
        self.send(&object(vec![
            ("type", string(kind)),
            ("session", string(session)),
        ]))
    }

    pub fn close(&mut self) -> Result<(), String> {
        self.open.clear();
        self.send(&object(vec![("type", string("close"))]))
    }

    pub fn session(&self) -> &str {
        &self.open
    }

    pub fn open(
        &mut self,
        session: &str,
        (columns, rows): (usize, usize),
        seat: &Seat,
    ) -> Result<(), String> {
        self.open = session.to_string();
        self.send(&object(vec![
            ("type", string("open")),
            ("session", string(session)),
            ("seat", seat.value()),
            ("columns", number(columns as u64)),
            ("rows", number(rows as u64)),
        ]))
    }

    pub fn size(&self, (columns, rows): (usize, usize)) -> Result<(), String> {
        self.send(&object(vec![
            ("type", string("size")),
            ("columns", number(columns as u64)),
            ("rows", number(rows as u64)),
        ]))
    }

    pub fn keys(&self, data: &str) -> Result<(), String> {
        self.send(&object(vec![
            ("type", string("keys")),
            ("data", string(data)),
        ]))
    }

    pub fn next(&mut self, within: Duration) -> Seen {
        let value = match self.inbox.recv_timeout(within) {
            Ok(value) => value,
            Err(RecvTimeoutError::Timeout) => return Seen::Quiet,
            Err(RecvTimeoutError::Disconnected) => return Seen::Lost,
        };
        let ours = text(&value, "session") == self.open;
        match kind(&value) {
            "screen" if ours => Seen::Screen(text(&value, "data").to_string()),
            "back" if ours => Seen::Back,
            "visit" if ours => Seen::Visit {
                workspace: text(&value, "workspace").to_string(),
                session: text(&value, "wanted").to_string(),
            },
            "moved" if ours => {
                self.open = text(&value, "to").to_string();
                Seen::Moved(self.open.clone())
            }
            "sessions" => Seen::Sessions(listed(&value)),
            "closed" if ours => Seen::Closed,
            "error" => Seen::Problem(text(&value, "text").to_string()),
            _ => Seen::Quiet,
        }
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        self.route.close();
    }
}

#[cfg(test)]
mod tests;
