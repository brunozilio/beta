mod kinds;
mod ocsf;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use access::{Principal, Role};
use json::Value;
use telemetry::logs::{self, Log, Severity};

use crate::journal;
use crate::value::{object, string, text};

const WAYS: [&str; 9] = [
    "terminal", "phone", "web", "print", "app", "watch", "agent", "daemon", "mcp",
];
const MOST_LEFT: usize = 10_000;
const LIFTED: [&str; 4] = ["role", "via", "trace", "span"];

static LEFT: Mutex<Vec<(PathBuf, String)>> = Mutex::new(Vec::new());

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct By {
    pub who: Principal,
    pub via: &'static str,
}

impl By {
    pub fn owner(via: &'static str) -> By {
        By {
            who: Principal::owner(),
            via,
        }
    }

    pub fn itself(name: &str, via: &'static str) -> By {
        By {
            who: Principal {
                id: name.to_string(),
                name: name.to_string(),
                role: Role::Operator,
            },
            via,
        }
    }

    pub fn value(&self) -> Value {
        object(vec![
            ("id", string(self.who.id.as_str())),
            ("name", string(self.who.name.as_str())),
            ("role", string(self.who.role.name())),
            ("via", string(self.via)),
        ])
    }

    pub fn read(value: &Value) -> Option<By> {
        let via = WAYS.into_iter().find(|way| *way == text(value, "via"))?;
        let who = Principal {
            id: text(value, "id").to_string(),
            name: text(value, "name").to_string(),
            role: Role::named(text(value, "role"))?,
        };
        (!who.id.is_empty()).then_some(By { who, via })
    }

    pub fn note(&self, home: &Path, what: &str, fields: &[(&str, &str)]) {
        let mut all = vec![("role", self.who.role.name()), ("via", self.via)];
        all.extend_from_slice(fields);
        note(home, (&self.who.id, &self.who.name), what, &all);
    }
}

pub fn path(home: &Path) -> PathBuf {
    home.join("logs").join("audit.jsonl")
}

fn now_ms() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(0))
}

fn given<'a>(fields: &[(&'a str, &'a str)], wanted: &str) -> &'a str {
    let found = fields.iter().find(|(name, _)| *name == wanted);
    found.map_or("", |(_, value)| value)
}

fn record(at_ms: i64, who: (&str, &str), what: &str, fields: &[(&str, &str)]) -> Value {
    let (id, name) = who;
    let kept: Vec<(&str, &str)> = fields
        .iter()
        .filter(|(name, value)| !value.is_empty() && !LIFTED.contains(name))
        .copied()
        .collect();
    let role = given(fields, "role");
    let fact = ocsf::Fact {
        at_ms,
        id,
        name,
        role,
        via: given(fields, "via"),
        did: what,
        fields: &kept,
    };
    let (class, body) = ocsf::event(&fact);
    let severity = match kinds::outcome(what).1 {
        kinds::Outcome::Done => Severity::Info,
        kinds::Outcome::Refused => Severity::Warn,
        kinds::Outcome::Failed => Severity::Error,
    };
    let event = format!("{}.audit.{}", sys::brand::name(), class.event());
    let roles = [role].into_iter().filter(|role| !role.is_empty());
    let roles = Value::Array(roles.map(string).collect());
    let attributes = vec![
        ("user.id", string(id)),
        ("user.name", string(name)),
        ("user.roles", roles),
        ("event.name", string(event.as_str())),
    ];
    let log = Log {
        at_ms,
        severity,
        event: &event,
        body,
        attributes,
        trace: given(fields, "trace"),
        span: given(fields, "span"),
    };
    logs::line(&log, &[])
}

pub fn note(home: &Path, who: (&str, &str), what: &str, fields: &[(&str, &str)]) {
    written(home, record(now_ms(), who, what, fields).to_json());
}

fn left() -> MutexGuard<'static, Vec<(PathBuf, String)>> {
    LEFT.lock().unwrap_or_else(PoisonError::into_inner)
}

fn written(home: &Path, line: String) {
    let path = path(home);
    let mut left = left();
    let waited = left.iter().any(|(each, _)| *each == path);
    left.push((path.clone(), line));
    let mine = left.iter().filter(|(each, _)| *each == path);
    let lines: Vec<&str> = mine.map(|(_, line)| line.as_str()).collect();
    match journal::append(&path, &lines.join("\n")) {
        Ok(()) => left.retain(|(each, _)| *each != path),
        Err(problem) => {
            if !waited {
                journal::note(home, &format!("the audit is not being written: {problem}"));
            }
            let excess = left.len().saturating_sub(MOST_LEFT);
            left.drain(..excess);
        }
    }
}

pub fn waiting(home: &Path) -> usize {
    let path = path(home);
    left().iter().filter(|(each, _)| *each == path).count()
}

#[cfg(test)]
mod tests;
