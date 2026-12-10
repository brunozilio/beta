use super::{Action, Hook, When};
use crate::codec::{object, string};
use crate::engine::{Engine, Inner, Part, user};
use json::Value;
use sdk::{Block, Show};

const HOOK_TIMEOUT_MS: u64 = 60_000;
const BLOCK: &str = "BLOCK";

pub enum Said {
    Quiet,
    Context(String),
    Blocked(String),
}

pub fn run(engine: &Engine, when: When, tool: Option<&str>, fields: Vec<(&str, Value)>) -> Said {
    if !engine.hooks.iter().any(|hook| hook.matches(when, tool)) {
        return Said::Quiet;
    }
    let mut event = vec![("event", string(when.name()))];
    event.extend(fields);
    let about = &object(event).to_json();
    let mut context = Vec::new();
    for hook in engine.hooks.iter().filter(|hook| hook.matches(when, tool)) {
        match one(engine, hook, about) {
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

fn one(engine: &Engine, hook: &Hook, about: &str) -> Said {
    match &hook.action {
        Action::Command(command) => command_said(engine, command, about),
        Action::Agent { name, prompt } => checker(engine, name, prompt, about),
    }
}

fn command_said(engine: &Engine, command: &str, about: &str) -> Said {
    let host = engine.host;
    let path = format!("{}/hook-event.json", host.home);
    if let Err(error) = host.files.write(&path, about) {
        return Said::Blocked(format!("the hook `{command}` could not run: {error}"));
    }
    let line = format!(
        "BETA_HOOK_EVENT='{}' {command}",
        path.replace('\'', "'\\''")
    );
    match host.shell.run(&line, &host.root, HOOK_TIMEOUT_MS) {
        Err(error) => Said::Blocked(format!("the hook `{command}` could not run: {error}")),
        Ok(output) if output.status != 0 && output.text.trim().is_empty() => Said::Blocked(
            format!("the hook `{command}` failed with status {}", output.status),
        ),
        Ok(output) if output.status != 0 => Said::Blocked(output.text.trim().to_string()),
        Ok(output) if output.text.trim().is_empty() => Said::Quiet,
        Ok(output) => Said::Context(output.text.trim().to_string()),
    }
}

fn checker(engine: &Engine, name: &str, prompt: &str, about: &str) -> Said {
    let front = engine.host.front;
    let Some(agent) = engine
        .parts
        .agents
        .iter()
        .find(|agent| agent.name() == name)
    else {
        return Said::Blocked(format!(
            "a hook names the agent `{name}`, which does not exist; fix the hooks in the configuration"
        ));
    };
    let quiet = Inner::new(front, name);
    let mut messages = vec![user(vec![Block::Text(format!("{prompt}\n\n{about}"))])];
    match engine.work(agent.as_ref(), &quiet, &mut messages, Part::Helper) {
        Err(refusal) => {
            front.show(&Show::Note(&format!(
                "The hook agent {name} failed: {refusal}"
            )));
            Said::Quiet
        }
        Ok(outcome) => answer(&outcome.text),
    }
}

fn answer(text: &str) -> Said {
    match text.trim().strip_prefix(BLOCK) {
        Some(reason) => Said::Blocked(reason.trim_start_matches(':').trim().to_string()),
        None if text.trim().is_empty() => Said::Quiet,
        None => Said::Context(text.trim().to_string()),
    }
}
