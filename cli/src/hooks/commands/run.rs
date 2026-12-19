use super::model::{Action, Hook, When};
use json::Value;
use sdk::ports::{Files, Shell};
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

const HOOK_TIMEOUT_MS: u64 = 60_000;
const BLOCK: &str = "BLOCK";

#[derive(Debug, PartialEq, Eq)]
pub enum Said {
    Quiet,
    Context(String),
    Blocked(String),
}

pub struct Place<'a> {
    pub files: &'a dyn Files,
    pub shell: &'a dyn Shell,
    pub home: &'a str,
    pub root: &'a str,
}

pub struct Event<'a> {
    pub when: When,
    pub tool: Option<&'a str>,
    pub fields: Vec<(&'a str, Value)>,
}

pub fn run(
    hooks: &[Hook],
    event: Event,
    place: &Place,
    agent: &dyn Fn(&str, &str) -> Said,
) -> Said {
    let Event { when, tool, fields } = event;
    if !hooks.iter().any(|hook| hook.matches(when, tool)) {
        return Said::Quiet;
    }
    let mut about = vec![("event", string(when.name()))];
    about.extend(fields);
    let about = &object(about).to_json();
    let mut context = Vec::new();
    for hook in hooks.iter().filter(|hook| hook.matches(when, tool)) {
        let said = match &hook.action {
            Action::Command(command) => {
                let folder = hook.folder.as_deref().unwrap_or(place.root);
                command_said(place, folder, command, about)
            }
            Action::Agent { name, prompt } => agent(name, &format!("{prompt}\n\n{about}")),
        };
        match said {
            Said::Blocked(reason) => return Said::Blocked(reason),
            Said::Context(text) => context.push(text),
            Said::Quiet => {}
        }
    }
    if context.is_empty() {
        Said::Quiet
    } else {
        Said::Context(context.join("\n\n"))
    }
}

fn event_file(home: &str) -> String {
    let unique = RandomState::new().build_hasher().finish();
    format!("{home}/hook-event-{unique:016x}.json")
}

fn command_said(place: &Place, folder: &str, command: &str, about: &str) -> Said {
    let path = event_file(place.home);
    if let Err(error) = place.files.write_private(&path, about) {
        return Said::Blocked(format!("the hook `{command}` could not run: {error}"));
    }
    let variable = sys::brand::variable("HOOK_EVENT");
    let env = [(variable.as_str(), path.as_str())];
    let ran = place.shell.run_with(command, folder, HOOK_TIMEOUT_MS, &env);
    let _ = place.files.remove(&path);
    match ran {
        Err(error) => Said::Blocked(format!("the hook `{command}` could not run: {error}")),
        Ok(output) if output.status != 0 && output.text.trim().is_empty() => Said::Blocked(
            format!("the hook `{command}` failed with status {}", output.status),
        ),
        Ok(output) if output.status != 0 => Said::Blocked(output.text.trim().to_string()),
        Ok(output) if output.text.trim().is_empty() => Said::Quiet,
        Ok(output) => Said::Context(output.text.trim().to_string()),
    }
}

pub fn answer(text: &str) -> Said {
    match text.trim().strip_prefix(BLOCK) {
        Some(reason) => Said::Blocked(reason.trim_start_matches(':').trim().to_string()),
        None if text.trim().is_empty() => Said::Quiet,
        None => Said::Context(text.trim().to_string()),
    }
}

pub(super) fn string(text: &str) -> Value {
    Value::String(text.to_string())
}

fn object(fields: Vec<(&str, Value)>) -> Value {
    let named = |(name, value): (&str, Value)| (name.to_string(), value);
    Value::Object(fields.into_iter().map(named).collect())
}

#[cfg(test)]
pub(super) mod tests;
