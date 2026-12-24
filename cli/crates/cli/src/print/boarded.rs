use super::front::{object, text};
use super::inbox::Inbox;
use json::Value;
use json::schema::{Schema, optional};
use sdk::{Tool, ToolCtx};
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

const LEFT: &str = "the board did not answer: the turn was interrupted or the board closed";

pub struct Line<W> {
    out: Mutex<W>,
    inbox: Inbox,
    asked: AtomicU64,
}

impl<W: Write + Send> Line<W> {
    fn ask(&self, (kind, tool): (&str, &str), arguments: Value) -> Result<Value, String> {
        let number = self.asked.fetch_add(1, Ordering::SeqCst) + 1;
        let line = object(vec![
            ("type", text("board")),
            ("id", Value::Number(number as f64)),
            ("kind", text(kind)),
            ("tool", text(tool)),
            ("arguments", arguments),
        ]);
        {
            let mut out = self.out.lock().unwrap_or_else(PoisonError::into_inner);
            let sent = writeln!(out, "{}", line.to_json()).and_then(|()| out.flush());
            sent.map_err(|error| format!("cannot reach the board: {error}"))?;
        }
        let reply = self.inbox.told(number).ok_or(LEFT)?;
        if let Some(why) = reply.get("error").and_then(Value::as_str) {
            return Err(why.to_string());
        }
        Ok(reply.get("told").cloned().unwrap_or(Value::Null))
    }
}

pub struct BoardRead<W>(Arc<Line<W>>);

pub struct BoardAct<W>(Arc<Line<W>>);

pub fn tools<W: Write + Send + 'static>(out: W, inbox: Inbox) -> Vec<Arc<dyn Tool>> {
    let line = Arc::new(Line {
        out: Mutex::new(out),
        inbox,
        asked: AtomicU64::new(0),
    });
    vec![
        Arc::new(BoardRead(Arc::clone(&line))),
        Arc::new(BoardAct(line)),
    ]
}

fn schema() -> Schema {
    Schema::Object(vec![
        optional(
            "tool",
            Schema::String,
            "The board tool to run; leave it out to list them with what each takes",
        ),
        optional(
            "arguments",
            Schema::String,
            "The arguments of the tool as a JSON object, as text",
        ),
    ])
}

impl<W: Write + Send> Line<W> {
    fn run(&self, kind: &str, args: &Value) -> Result<String, String> {
        let field = |name: &str| args.get(name).and_then(Value::as_str).unwrap_or("").trim();
        let arguments = match field("arguments") {
            "" => object(Vec::new()),
            given => json::parse(given)
                .map_err(|error| format!("arguments is not valid JSON: {error}"))?,
        };
        if arguments.as_object().is_none() {
            return Err("arguments must be a JSON object, such as {\"id\":\"...\"}".to_string());
        }
        self.ask((kind, field("tool")), arguments)
            .map(|told| told.to_json())
    }
}

impl<W: Write + Send> Tool for BoardRead<W> {
    fn name(&self) -> &'static str {
        "BoardRead"
    }

    fn description(&self) -> &'static str {
        "Read the board this task lives on, as the person who asked for this turn sees it: the other tasks with their state, plan, errors and conversation, their diffs, and the squads. Use it when the person mentions another task or session, by its title or its address (the id ends the address of a task). The main tools are `list_tasks` (`words` finds a title), `get_task` (`id`; what went wrong is at the end of its conversation) and `get_diff` (`id`). Leave `tool` out to list them all."
    }

    fn schema(&self) -> Schema {
        schema()
    }

    fn read_only(&self) -> bool {
        true
    }

    fn main_only(&self) -> bool {
        true
    }

    fn run(&self, _ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        self.0.run("read", args)
    }
}

impl<W: Write + Send> Tool for BoardAct<W> {
    fn name(&self) -> &'static str {
        "BoardAct"
    }

    fn description(&self) -> &'static str {
        "Change another task of the board this task lives on, as the person who asked for this turn: create one, start or stop it, move it, or send its agent a message. Use it only when the person asks for that. It never touches this task, approves, merges or deletes anything: the person does that on the board. Leave `tool` out to list the tools with what each takes."
    }

    fn schema(&self) -> Schema {
        schema()
    }

    fn read_only(&self) -> bool {
        false
    }

    fn main_only(&self) -> bool {
        true
    }

    fn run(&self, _ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        self.0.run("act", args)
    }
}

#[cfg(test)]
mod tests;
