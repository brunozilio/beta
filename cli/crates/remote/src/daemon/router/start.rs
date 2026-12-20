use std::path::Path;

use json::Value;

use super::Start;
use super::state::{State, error, send};
use crate::value::{object, string, text};

const LONGEST_PROMPT: usize = 20_000;
const MOST_VARIABLES: usize = 1_000;
const LARGEST_ENVIRONMENT: usize = 1 << 20;

fn plain(id: &str) -> bool {
    id.len() <= 200
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

fn variable(name: &str, value: &Value) -> Option<(String, String)> {
    let value = value.as_str()?;
    let plain = !name.is_empty() && !name.contains(['=', '\0']) && !value.contains('\0');
    plain.then(|| (name.to_string(), value.to_string()))
}

pub(in crate::daemon) fn environment(body: &Value) -> Result<Vec<(String, String)>, String> {
    let Some(given) = body.get("environment") else {
        return Ok(Vec::new());
    };
    let refused = || {
        format!(
            "An environment is up to {MOST_VARIABLES} text variables of {LARGEST_ENVIRONMENT} bytes in all, with no NUL and no = in a name."
        )
    };
    let pairs = given.as_object().ok_or_else(refused)?;
    let size: usize = pairs
        .iter()
        .map(|(name, value)| name.len() + value.as_str().map_or(0, str::len))
        .sum();
    if pairs.len() > MOST_VARIABLES || size > LARGEST_ENVIRONMENT {
        return Err(refused());
    }
    pairs
        .iter()
        .map(|(name, value)| variable(name, value).ok_or_else(refused))
        .collect()
}

pub(super) fn start(state: &mut State, phone: u64, body: &Value) -> Option<Start> {
    let (workspace, resume) = (text(body, "workspace"), text(body, "resume"));
    let prompt = text(body, "prompt").trim();
    let folder = Path::new(workspace);
    let entry = state.phones.get(&phone);
    let local = entry.is_some_and(|entry| entry.local());
    let seated = entry.is_some_and(|entry| entry.seated());
    let carried = if local {
        environment(body)
    } else {
        Ok(Vec::new())
    };
    let refused = if !folder.is_absolute() || !folder.is_dir() {
        Some(format!(
            "{workspace} is not a folder on this computer; give its full path."
        ))
    } else if !plain(resume) {
        Some(format!("{resume} is not a session id."))
    } else if prompt.chars().count() > LONGEST_PROMPT || prompt.contains('\0') {
        Some(format!(
            "A task can hold up to {LONGEST_PROMPT} characters and no NUL; shorten it."
        ))
    } else {
        carried.as_ref().err().cloned()
    };
    if let Some(problem) = refused {
        if let Some(entry) = state.phones.get(&phone) {
            send(&entry.outbox, &error(&problem));
        }
        return None;
    }
    let by = state.phones.get(&phone)?.by();
    state.next += 1;
    let ticket = format!("t{}-{}", phone, state.next);
    state.tickets.insert(ticket.clone(), phone);
    Some(Start {
        phone,
        workspace: workspace.to_string(),
        ticket,
        resume: resume.to_string(),
        prompt: prompt.to_string(),
        held: seated && body.get("held") == Some(&Value::Bool(true)),
        environment: carried.unwrap_or_default(),
        by,
    })
}

pub(super) fn say(state: &State, phone: u64, body: &Value) {
    let (session, said) = (text(body, "session"), text(body, "text").trim());
    let problem = if state.agent(session).is_none() {
        "That session is gone; pick another one."
    } else if said.is_empty() || said.chars().count() > LONGEST_PROMPT {
        "Write a reply of up to 20000 characters."
    } else {
        let mut told = vec![("type", string("say")), ("text", string(said))];
        if let Some(entry) = state.phones.get(&phone) {
            told.push(("by", entry.by().value()));
        }
        state.tell_agent(session, &object(told));
        return;
    };
    if let Some(entry) = state.phones.get(&phone) {
        send(&entry.outbox, &error(problem));
    }
}
