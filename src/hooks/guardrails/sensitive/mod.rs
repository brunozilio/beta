mod contact;
mod digits;
mod jwt;
mod pii;
mod scan;

use super::writes::writes;
use crate::memory;
use json::Value;
use sdk::{Attempt, Guardrail, Past};

pub use scan::Found;

const WRITTEN: [(&str, &str); 3] = [
    ("Write", "content"),
    ("Edit", "new_string"),
    ("NotebookEdit", "new_source"),
];

pub fn credential(text: &str) -> Option<Found> {
    scan::credential(text).or_else(|| jwt::token(text))
}

pub fn every(text: &str) -> Vec<(&'static str, String)> {
    let secrets = scan::credentials(text).into_iter().chain(jwt::tokens(text));
    let personal = pii::cards(text)
        .into_iter()
        .chain(pii::documents(text))
        .chain(contact::contacts(text));
    let mut found: Vec<(&'static str, String)> = secrets
        .map(|each| ("secret", each.value))
        .chain(personal.map(|each| ("pii", each.value)))
        .collect();
    found.dedup();
    found
}

pub fn personal(text: &str) -> Option<Found> {
    pii::card(text)
        .or_else(|| pii::document(text))
        .or_else(|| contact::contact(text))
}

const COMMANDS: [&str; 2] = ["Bash", "Monitor"];

fn command(attempt: &Attempt) -> Option<String> {
    if !COMMANDS.contains(&attempt.tool) {
        return None;
    }
    let command = attempt.args.get("command").and_then(Value::as_str)?;
    if !writes(command) && !command.contains("git commit") {
        return None;
    }
    let found = credential(command).or_else(|| pii::card(command))?;
    Some(format!(
        "this command writes what looks like a real {} ({}) to a file or a commit; allow it only if the value is meant to be there, otherwise the agent should use the name of an environment variable",
        found.label, found.shown
    ))
}

pub struct Sensitive;

impl Guardrail for Sensitive {
    fn name(&self) -> &'static str {
        "sensitive"
    }

    fn check(&self, _attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        Ok(())
    }

    fn confirm(&self, attempt: &Attempt) -> Option<String> {
        if let Some(reason) = command(attempt) {
            return Some(reason);
        }
        let written = WRITTEN
            .iter()
            .find(|(tool, _)| *tool == attempt.tool)
            .and_then(|(_, key)| attempt.args.get(key))
            .and_then(Value::as_str)?;
        if let Some(found) = credential(written) {
            return Some(format!(
                "this writes what looks like a real {} ({}) to a file; allow it only if the value is meant to be there, otherwise the agent should write a placeholder or the name of an environment variable",
                found.label, found.shown
            ));
        }
        if let Some(found) = pii::card(written) {
            return Some(format!(
                "this writes what looks like a real {} ({}) to a file; allow it only if it is test data",
                found.label, found.shown
            ));
        }
        let folder = format!("{}/", memory::folder(attempt.root));
        let remembered = attempt.paths.iter().any(|path| path.starts_with(&folder));
        let found = remembered.then(|| personal(written)).flatten()?;
        Some(format!(
            "this saves what looks like a {} ({}) to the agent's memory; allow it only if it must be kept",
            found.label, found.shown
        ))
    }
}

#[cfg(test)]
mod tests;
