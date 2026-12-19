use std::path::{Path, PathBuf};

use json::Value;

use crate::journal;
use crate::value::{object, string};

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
