use crate::codec::{Fields, get};
use json::Value;
use sdk::hook::Event;
use sdk::ports::Files;
use sdk::{Attempt, Past};

pub const EVENTS: [&str; 5] = [
    "SessionStart",
    "SessionEnd",
    "PreToolUse",
    "PostToolUse",
    "Stop",
];

fn past(past: &Past) -> Value {
    Fields::new()
        .with("tool", &past.tool)
        .with("args", &past.args)
        .with("ok", &past.ok)
        .done()
}

fn attempt(attempt: &Attempt) -> Value {
    Fields::new()
        .with("tool", &attempt.tool.to_string())
        .value("args", attempt.args.clone())
        .with("read_only", &attempt.read_only)
        .with("edits", &attempt.edits)
        .with("paths", &attempt.paths.to_vec())
        .with("root", &attempt.root.to_string())
        .with("skill", &attempt.skill.map(str::to_string))
        .done()
}

pub fn input(event: &Event) -> Option<Value> {
    let value = match event {
        Event::SessionStart { resumed } => Fields::new().with("resumed", resumed).done(),
        Event::SessionEnd => Fields::new().done(),
        Event::PreToolUse {
            attempt: tried,
            past: before,
        } => Fields::new()
            .value("attempt", attempt(tried))
            .value("past", Value::Array(before.iter().map(past).collect()))
            .done(),
        Event::PostToolUse { past: done, text } => Fields::new()
            .value("past", past(done))
            .with("text", &text.to_string())
            .done(),
        Event::Stop { answer } => Fields::new().with("answer", &answer.to_string()).done(),
        Event::Custom { input, .. } => (*input).clone(),
        _ => return None,
    };
    Some(value)
}

fn past_of(value: &Value) -> Result<Past, String> {
    Ok(Past {
        tool: get(value, "tool")?,
        args: get(value, "args")?,
        ok: get(value, "ok")?,
    })
}

pub struct Tried {
    tool: String,
    args: Value,
    read_only: bool,
    edits: bool,
    paths: Vec<String>,
    root: String,
    skill: Option<String>,
}

pub enum Owned {
    SessionStart(bool),
    SessionEnd,
    PreToolUse(Box<Tried>, Vec<Past>),
    PostToolUse(Past, String),
    Stop(String),
    Custom(String, Value),
}

fn tried(value: &Value) -> Result<Tried, String> {
    Ok(Tried {
        tool: get(value, "tool")?,
        args: value.get("args").cloned().unwrap_or(Value::Null),
        read_only: get(value, "read_only")?,
        edits: get(value, "edits")?,
        paths: get(value, "paths")?,
        root: get(value, "root")?,
        skill: get(value, "skill")?,
    })
}

impl Owned {
    pub fn of(event: &str, input: &Value) -> Result<Owned, String> {
        Ok(match event {
            "SessionStart" => Owned::SessionStart(get(input, "resumed")?),
            "SessionEnd" => Owned::SessionEnd,
            "PreToolUse" => {
                let attempt = input.get("attempt").unwrap_or(&Value::Null);
                let past: Vec<Value> = get(input, "past")?;
                let past = past.iter().map(past_of).collect::<Result<_, _>>()?;
                Owned::PreToolUse(Box::new(tried(attempt)?), past)
            }
            "PostToolUse" => {
                let done = input.get("past").unwrap_or(&Value::Null);
                Owned::PostToolUse(past_of(done)?, get(input, "text")?)
            }
            "Stop" => Owned::Stop(get(input, "answer")?),
            other if sdk::hook::BUILT_IN.contains(&other) => {
                return Err(format!("a plugin's hook cannot hear {other}"));
            }
            other => Owned::Custom(other.to_string(), input.clone()),
        })
    }

    pub fn with<R>(&self, files: &dyn Files, run: impl FnOnce(&Event) -> R) -> R {
        match self {
            Owned::SessionStart(resumed) => run(&Event::SessionStart { resumed: *resumed }),
            Owned::SessionEnd => run(&Event::SessionEnd),
            Owned::PreToolUse(tried, past) => {
                let attempt = Attempt {
                    tool: &tried.tool,
                    args: &tried.args,
                    read_only: tried.read_only,
                    edits: tried.edits,
                    paths: &tried.paths,
                    root: &tried.root,
                    files,
                    skill: tried.skill.as_deref(),
                };
                run(&Event::PreToolUse {
                    attempt: &attempt,
                    past,
                })
            }
            Owned::PostToolUse(past, text) => run(&Event::PostToolUse { past, text }),
            Owned::Stop(answer) => run(&Event::Stop { answer }),
            Owned::Custom(name, input) => run(&Event::Custom { name, input }),
        }
    }
}
