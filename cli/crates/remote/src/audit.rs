use std::path::{Path, PathBuf};

use access::{Principal, Role};
use json::Value;

use crate::journal;
use crate::value::{object, string, text};

const WAYS: [&str; 6] = ["terminal", "phone", "web", "print", "app", "watch"];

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
    journal::append(&path(home), &line.to_json());
}

#[cfg(test)]
mod tests;
