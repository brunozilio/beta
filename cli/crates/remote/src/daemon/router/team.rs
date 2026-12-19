use access::{Permission, Principal};
use json::Value;

use super::state::{EVENTS, State};
use crate::files;
use crate::value::{kind, object, string, text};

const FILE: &str = "owners.json";
const KEPT: usize = 5_000;
const GONE: &str = "That session is gone; pick another one.";
const COMMANDS: [&str; 11] = [
    "btw", "clear", "compact", "context", "exit", "metrics", "recap", "rename", "skills", "status",
    "usage",
];

#[derive(Debug, Clone, Default)]
pub(super) struct Owners(Vec<(String, String)>);

impl Owners {
    pub(super) fn load(home: &std::path::Path) -> Owners {
        let kept = files::load(home, FILE);
        let each = |value: &Value| {
            let (session, person) = (text(value, "session"), text(value, "person"));
            (!session.is_empty()).then(|| (session.to_string(), person.to_string()))
        };
        Owners(
            kept.as_array()
                .unwrap_or_default()
                .iter()
                .filter_map(each)
                .collect(),
        )
    }

    pub(super) fn of(&self, session: &str) -> Option<&str> {
        let found = self.0.iter().find(|(each, _)| each == session);
        found.map(|(_, person)| person.as_str())
    }

    pub(super) fn set(&mut self, home: &std::path::Path, session: &str, person: &str) {
        if self.of(session) == Some(person) {
            return;
        }
        self.0.retain(|(each, _)| each != session);
        self.0.push((session.to_string(), person.to_string()));
        let excess = self.0.len().saturating_sub(KEPT);
        self.0.drain(..excess);
        let each = |(session, person): &(String, String)| {
            object(vec![
                ("session", string(session.as_str())),
                ("person", string(person.as_str())),
            ])
        };
        files::save(home, FILE, &Value::Array(self.0.iter().map(each).collect()));
    }
}

fn command(said: &str) -> Option<&str> {
    let rest = said.trim_start().strip_prefix('/')?;
    rest.split_whitespace().next().or(Some(""))
}

fn takes(said: &str) -> Result<(), String> {
    match command(said) {
        Some(name) if !COMMANDS.contains(&name) => Err(format!(
            "/{name} changes this server or is not for a shared one; ask an administrator"
        )),
        _ => Ok(()),
    }
}

impl State {
    pub(super) fn limited(&self, principal: &Principal) -> bool {
        self.team.private && !principal.may(Permission::Manage)
    }

    pub(super) fn sees(&self, principal: &Principal, session: &str) -> bool {
        !self.limited(principal) || self.owners.of(session) == Some(principal.id.as_str())
    }

    pub(super) fn fits(&self, phone: u64, body: &Value) -> Result<(), String> {
        let Some(entry) = self.phones.get(&phone) else {
            return Err(GONE.to_string());
        };
        if !self.limited(&entry.principal) {
            return Ok(());
        }
        for named in ["session", "resume"] {
            let session = text(body, named);
            if !session.is_empty() && !self.sees(&entry.principal, session) {
                return Err(GONE.to_string());
            }
        }
        match kind(body) {
            "open" if text(body, "form") != EVENTS => {
                Err("This server shows sessions only as events; use its web page.".to_string())
            }
            "keys" => Err("This server takes messages, not keys; use its web page.".to_string()),
            "start" if !self.team.holds(text(body, "workspace")) => Err(
                "That folder is not one of this server's; pick one from the list or ask an administrator to add it."
                    .to_string(),
            ),
            "start" => takes(text(body, "prompt")),
            "say" => takes(text(body, "text")),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests;
