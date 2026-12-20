use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use access::{Principal, Role};
use json::Value;

use crate::journal;
use crate::value::{object, string, text};

const WAYS: [&str; 8] = [
    "terminal", "phone", "web", "print", "app", "watch", "agent", "daemon",
];
const MOST_LEFT: usize = 10_000;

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

pub fn note(home: &Path, who: (&str, &str), what: &str, fields: &[(&str, &str)]) {
    let (id, name) = who;
    let mut line = vec![
        ("at", string(journal::now())),
        ("id", string(id)),
        ("name", string(name)),
        ("did", string(what)),
    ];
    let given = fields.iter().filter(|(_, value)| !value.is_empty());
    line.extend(given.map(|(name, value)| (*name, string(*value))));
    let line: Value = object(line);
    written(home, line.to_json());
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
