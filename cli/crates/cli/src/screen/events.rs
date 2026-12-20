use super::mirrors::Settings;
use super::ops::Op;
use crate::print::front::{object, text};
use json::Value;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use ui::live::End;
use ui::theme::TodoStatus;

use super::lock;

const MOST_REPLIES: usize = 100;

pub type Tell = Box<dyn Fn(u64, Value) + Send + Sync>;

#[derive(Default)]
pub struct Followers {
    list: Mutex<Vec<u64>>,
    tell: OnceLock<Tell>,
    shown: Mutex<String>,
    asks: Mutex<Vec<(u64, Value)>>,
    replies: Mutex<VecDeque<(u64, (u64, Value))>>,
    next: AtomicU64,
}

fn typed(kind: &str, mut fields: Vec<(&str, Value)>) -> Value {
    fields.insert(0, ("type", text(kind)));
    object(fields)
}

fn optional(value: Option<&String>) -> Value {
    value.map_or(Value::Null, |value| text(value))
}

fn lines(lines: &[String]) -> Value {
    Value::Array(lines.iter().map(|line| text(&plain(line))).collect())
}

fn plain(styled: &str) -> String {
    toolbox::ansi::strip(styled)
}

pub fn event(op: &Op) -> Value {
    match &op.safe() {
        Op::Welcome(shown) => typed("welcome", vec![("lines", lines(shown))]),
        Op::Print(said) => typed("print", vec![("text", text(&plain(said)))]),
        Op::Notice(said) => typed("note", vec![("text", text(&plain(said)))]),
        Op::Echo(said) => typed("prompt", vec![("text", text(said))]),
        Op::Stream(said, true) => typed("thinking", vec![("text", text(said))]),
        Op::Stream(said, false) => typed("text", vec![("text", text(said))]),
        Op::Call {
            name,
            args,
            preview,
        } => typed(
            "tool_call",
            vec![
                ("name", text(name)),
                ("args", args.clone()),
                ("preview", optional(preview.as_ref())),
            ],
        ),
        Op::Result {
            name,
            ok,
            text: said,
            diff,
        } => typed(
            "tool_result",
            vec![
                ("name", text(name)),
                ("ok", Value::Bool(*ok)),
                ("text", text(said)),
                ("preview", optional(diff.as_ref())),
            ],
        ),
        Op::Tokens(count) => typed("tokens", vec![("output", Value::Number(*count as f64))]),
        Op::Running(said) => typed("running", vec![("text", text(&plain(said)))]),
        Op::BeginTurn => typed("turn_start", Vec::new()),
        Op::EndTurn => typed("turn_end", Vec::new()),
        Op::Clear => typed("clear", Vec::new()),
        other => agent(other),
    }
}

fn agent(op: &Op) -> Value {
    match op {
        Op::AgentStart {
            id, agent, label, ..
        } => typed(
            "agent_start",
            vec![
                ("id", text(id)),
                ("agent", text(agent)),
                ("label", text(label)),
            ],
        ),
        Op::AgentStep { id, step, tokens } => typed(
            "agent_step",
            vec![
                ("id", text(id)),
                ("step", text(step)),
                ("tokens", Value::Number(*tokens as f64)),
            ],
        ),
        Op::AgentText { id, text: said } => {
            typed("agent_text", vec![("id", text(id)), ("text", text(said))])
        }
        Op::AgentResult { id, ok, text: said } => typed(
            "agent_result",
            vec![
                ("id", text(id)),
                ("ok", Value::Bool(*ok)),
                ("text", text(said)),
            ],
        ),
        Op::AgentDone {
            id,
            text: said,
            end,
            ..
        } => typed(
            "agent_done",
            vec![
                ("id", text(id)),
                ("ended", text(ended(*end))),
                ("text", text(said)),
            ],
        ),
        Op::Tasks(tasks) => {
            let each = tasks.iter().map(|task| {
                let status = match task.status {
                    TodoStatus::Pending => "pending",
                    TodoStatus::InProgress => "running",
                    TodoStatus::Completed => "done",
                };
                object(vec![
                    ("text", text(&task.content)),
                    ("status", text(status)),
                ])
            });
            typed("tasks", vec![("tasks", Value::Array(each.collect()))])
        }
        _ => typed("unknown", Vec::new()),
    }
}

fn ended(end: End) -> &'static str {
    match end {
        End::Done => "done",
        End::Failed => "failed",
        End::Stopped => "stopped",
    }
}

pub fn settings(settings: &Settings) -> Value {
    let modes = settings.modes.iter().map(|(name, _)| text(name));
    let mode = settings.modes.get(settings.mode);
    let menu = settings.menu.iter().map(|entry| {
        object(vec![
            ("name", text(&entry.name)),
            ("description", text(&entry.description)),
        ])
    });
    typed(
        "settings",
        vec![
            ("title", text(&settings.title)),
            ("model", text(&settings.model)),
            ("context", text(&settings.hint)),
            ("mode", mode.map_or(Value::Null, |(name, _)| text(name))),
            ("modes", Value::Array(modes.collect())),
            ("commands", Value::Array(menu.collect())),
            ("queued", lines(&settings.queued)),
            ("suggestion", text(&settings.suggestion)),
        ],
    )
}

impl Followers {
    pub fn wire(&self, tell: Tell) {
        let _ = self.tell.set(tell);
    }

    fn say(&self, phone: u64, event: Value) {
        if let Some(tell) = self.tell.get() {
            tell(phone, event);
        }
    }

    pub fn broadcast(&self, event: impl FnOnce() -> Value) {
        let list = lock(&self.list).clone();
        if list.is_empty() {
            return;
        }
        let event = event();
        for phone in list {
            self.say(phone, event.clone());
        }
    }

    pub fn join(&self, phone: u64, ops: &[Op], kept: &Settings) {
        {
            let mut list = lock(&self.list);
            if !list.contains(&phone) {
                list.push(phone);
            }
        }
        let events = ops.iter().map(event).collect();
        self.say(
            phone,
            typed("snapshot", vec![("events", Value::Array(events))]),
        );
        self.say(phone, settings(kept));
        for (_, ask) in lock(&self.asks).iter() {
            self.say(phone, ask.clone());
        }
    }

    pub fn any(&self) -> bool {
        !lock(&self.list).is_empty()
    }

    pub fn leave(&self, phone: u64) {
        lock(&self.list).retain(|each| *each != phone);
    }

    pub fn settled(&self, kept: &Settings) {
        if lock(&self.list).is_empty() {
            return;
        }
        let event = settings(kept);
        let line = event.to_json();
        let mut shown = lock(&self.shown);
        if *shown != line {
            *shown = line;
            self.broadcast(|| event);
        }
    }

    pub fn ask(&self, ask: impl FnOnce(u64) -> Value) -> u64 {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let event = ask(id);
        lock(&self.asks).push((id, event.clone()));
        self.broadcast(|| event);
        id
    }

    pub fn replied(&self, id: u64, reply: (u64, Value)) {
        let known = lock(&self.asks).iter().any(|(each, _)| *each == id);
        let mut replies = lock(&self.replies);
        if known && replies.len() < MOST_REPLIES {
            replies.push_back((id, reply));
        }
    }

    pub fn reply(&self, id: u64) -> Option<(u64, Value)> {
        let mut replies = lock(&self.replies);
        let at = replies.iter().position(|(each, _)| *each == id)?;
        replies.remove(at).map(|(_, reply)| reply)
    }

    pub fn answered(&self, id: u64) {
        lock(&self.asks).retain(|(each, _)| *each != id);
        lock(&self.replies).retain(|(each, _)| *each != id);
        let number = Value::Number(id as f64);
        self.broadcast(|| typed("answered", vec![("id", number)]));
    }
}

#[cfg(test)]
mod tests;
