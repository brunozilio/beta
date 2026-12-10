use json::Value;
use sdk::{Block, Message, Role, Show, Task};

use crate::value::{number, object, plain, string, text};

const AGENT_TOOL: &str = "agent";

#[derive(Default)]
pub struct Calls {
    next: u64,
    open: Vec<(u64, String)>,
}

impl Calls {
    fn start(&mut self, name: &str) -> u64 {
        self.next += 1;
        self.open.push((self.next, name.to_string()));
        self.next
    }

    fn finish(&mut self, name: &str) -> u64 {
        match self.open.iter().position(|(_, open)| open == name) {
            Some(at) => self.open.remove(at).0,
            None => 0,
        }
    }

    pub fn event(&mut self, show: &Show) -> Option<Value> {
        let event = match show {
            Show::Text(piece) => piece_of("text", piece),
            Show::Thinking(piece) => piece_of("thinking", piece),
            Show::Call { name, .. } | Show::Result { name, .. } if *name == AGENT_TOOL => {
                return None;
            }
            Show::AgentText { .. } | Show::AgentResult { .. } => return None,
            Show::Call {
                name,
                args,
                preview,
            } => call(self.start(name), name, args, *preview),
            Show::Result {
                name,
                ok,
                text,
                preview,
            } => result(self.finish(name), *ok, text, *preview),
            Show::Usage { input, output } => object(vec![
                ("kind", string("usage")),
                ("input", number(*input)),
                ("output", number(*output)),
            ]),
            Show::Note(text) => note(text),
            Show::Tasks(tasks) => tasks_of(tasks),
            Show::AgentStart { agent, label, args } => {
                agent_start(agent, label, text(args, "prompt"))
            }
            Show::AgentStep {
                label,
                step,
                tokens,
            } => object(vec![
                ("kind", string("agent_step")),
                ("label", string(*label)),
                ("step", string(*step)),
                ("tokens", number(*tokens)),
            ]),
            Show::AgentDone { label, ok, text } => agent_done(label, *ok, text),
        };
        Some(event)
    }
}

pub fn user(text: &str) -> Value {
    object(vec![("kind", string("user")), ("text", string(text))])
}

pub fn note(text: &str) -> Value {
    object(vec![
        ("kind", string("note")),
        ("text", string(plain(text))),
    ])
}

fn piece_of(kind: &str, piece: &str) -> Value {
    object(vec![("kind", string(kind)), ("text", string(piece))])
}

fn optional(preview: Option<&str>) -> Value {
    preview.map_or(Value::Null, string)
}

fn call(id: u64, name: &str, args: &Value, preview: Option<&str>) -> Value {
    object(vec![
        ("kind", string("call")),
        ("id", number(id)),
        ("name", string(name)),
        ("args", args.clone()),
        ("preview", optional(preview)),
    ])
}

fn result(id: u64, ok: bool, text: &str, preview: Option<&str>) -> Value {
    object(vec![
        ("kind", string("result")),
        ("id", number(id)),
        ("ok", Value::Bool(ok)),
        ("text", string(text)),
        ("preview", optional(preview)),
    ])
}

fn agent_start(agent: &str, label: &str, prompt: &str) -> Value {
    object(vec![
        ("kind", string("agent_start")),
        ("agent", string(agent)),
        ("label", string(label)),
        ("prompt", string(prompt)),
    ])
}

fn agent_done(label: &str, ok: bool, text: &str) -> Value {
    object(vec![
        ("kind", string("agent_done")),
        ("label", string(label)),
        ("ok", Value::Bool(ok)),
        ("text", string(text)),
    ])
}

fn tasks_of(tasks: &[(String, Task)]) -> Value {
    let status = |task: &Task| match task {
        Task::Pending => "pending",
        Task::Running => "running",
        Task::Finished => "finished",
    };
    let list = tasks.iter().map(|(content, task)| {
        object(vec![
            ("content", string(content.as_str())),
            ("status", string(status(task))),
        ])
    });
    object(vec![
        ("kind", string("tasks")),
        ("tasks", Value::Array(list.collect())),
    ])
}

pub fn merge(history: &mut Vec<Value>, event: Value) {
    let kind = text(&event, "kind");
    let streamed = kind == "text" || kind == "thinking";
    if let Some(Value::Object(last)) = history.last_mut()
        && streamed
        && last
            .iter()
            .any(|(key, value)| key == "kind" && value.as_str() == Some(kind))
        && let Some((_, Value::String(joined))) = last.iter_mut().find(|(key, _)| key == "text")
    {
        joined.push_str(text(&event, "text"));
        return;
    }
    history.push(event);
}

pub fn history(messages: &[Message]) -> Vec<Value> {
    let mut calls: Vec<(String, u64, bool)> = Vec::new();
    let mut out = Vec::new();
    for message in messages {
        for block in &message.blocks {
            if let Some(event) = replayed(message.role, block, &mut calls) {
                out.push(event);
            }
        }
    }
    out
}

fn replayed(role: Role, block: &Block, calls: &mut Vec<(String, u64, bool)>) -> Option<Value> {
    match block {
        Block::Text(words) if role == Role::User => Some(user(words)),
        Block::Text(words) => Some(piece_of("text", words)),
        Block::Thinking { text, .. } if !text.is_empty() => Some(piece_of("thinking", text)),
        Block::ToolUse { id, name, input } => {
            let number = calls.len() as u64 + 1;
            let agent = name == AGENT_TOOL;
            calls.push((id.clone(), number, agent));
            Some(if agent {
                let label = text(input, "description");
                agent_start(text(input, "agent"), label, text(input, "prompt"))
            } else {
                call(number, name, input, None)
            })
        }
        Block::ToolResult {
            id,
            content,
            is_error,
            ..
        } => {
            let (_, number, agent) = calls.iter().find(|(call, ..)| call == id)?;
            Some(if *agent {
                agent_done("", !is_error, content)
            } else {
                result(*number, !is_error, content, None)
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
