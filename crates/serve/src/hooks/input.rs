use json::Value;
use sdk::extend::{Attempt, Past, Reading};
use sdk::hook::{Ending, Event, Room, Stream};
use sdk::{Message, StopReason};
use wire::codec::{Fields, Wire};

pub(crate) fn messages(messages: &[Message]) -> Value {
    messages.to_vec().put()
}

fn named(pairs: &[(&str, &str)]) -> Value {
    let each = pairs.iter().map(|(name, description)| {
        Fields::new()
            .with("name", &name.to_string())
            .with("description", &description.to_string())
            .done()
    });
    Value::Array(each.collect())
}

pub(crate) fn attempt(attempt: &Attempt) -> Value {
    Fields::new()
        .with("tool", &attempt.tool.to_string())
        .with("args", attempt.args)
        .with("read_only", &attempt.read_only)
        .with("edits", &attempt.edits)
        .with("paths", &attempt.paths.to_vec())
        .with("root", &attempt.root.to_string())
        .with("skill", &attempt.skill.map(str::to_string))
        .done()
}

fn past(past: &Past) -> Value {
    Fields::new()
        .with("tool", &past.tool)
        .with("args", &past.args)
        .with("ok", &past.ok)
        .done()
}

fn room(room: &Room) -> Value {
    Fields::new()
        .with("used", &room.used)
        .with("window", &room.window)
        .with("compactAt", &room.compact_at)
        .done()
}

fn reading(reading: &Reading) -> Value {
    Fields::new()
        .with("turn", &reading.turn)
        .with("context", &reading.context)
        .with("window", &reading.window)
        .with("input", &reading.input)
        .with("cached", &reading.cached)
        .with("output", &reading.output)
        .with("cost", &reading.cost)
        .with("credits", &reading.credits)
        .with("elapsed_ms", &reading.elapsed_ms)
        .done()
}

pub(crate) fn ending(ending: &Ending) -> Value {
    let (text, ended) = match ending {
        Ending::Answered(text) => (*text, "done"),
        Ending::Cancelled => ("", "cancelled"),
        Ending::Failed(text) => (*text, "error"),
    };
    Fields::new()
        .with("text", &text.to_string())
        .with("ended", &ended.to_string())
        .done()
}

fn stream(kind: Stream) -> String {
    match kind {
        Stream::Text => "text",
        Stream::Thinking => "thinking",
        Stream::ToolInput => "tool_input",
    }
    .to_string()
}

fn stop(reason: StopReason) -> String {
    reason.as_str().to_string()
}

pub(crate) fn input(event: &Event) -> Value {
    session_input(event).unwrap_or_else(|| turn_input(event))
}

fn session_input(event: &Event) -> Option<Value> {
    let fields = match event {
        Event::SessionStart { resumed } => Fields::new().with("resumed", resumed),
        Event::SessionEnd | Event::Idle => Fields::new(),
        Event::SystemPrompt {
            system,
            agents,
            skills,
        } => Fields::new()
            .with("system", &system.to_string())
            .value("agents", named(agents))
            .value("skills", named(skills)),
        Event::ConversationRewritten { messages: kept, by } => Fields::new()
            .value("messages", messages(kept))
            .with("by", &by.to_string()),
        Event::MessagesAppended { messages: added } => {
            Fields::new().value("messages", messages(added))
        }
        Event::SettingsSaved { config, changed } => Fields::new()
            .with("config", *config)
            .with("changed", changed),
        Event::FolderAdded { folder } => Fields::new().with("folder", &folder.to_string()),
        Event::Custom { input, .. } => return Some((*input).clone()),
        _ => return None,
    };
    Some(fields.done())
}

fn turn_input(event: &Event) -> Value {
    let fields = match event {
        Event::UserPromptSubmit {
            text,
            message,
            room: space,
        } => Fields::new()
            .value(
                "prompt",
                Fields::new().with("text", &text.to_string()).done(),
            )
            .with("message", *message)
            .value("room", room(space)),
        Event::SubagentStart { .. } | Event::SubagentStop { .. } => return subagent(event),
        Event::PreModelCall { calls } => Fields::new().with("calls", &(*calls as u64)),
        Event::ModelRequest {
            system,
            messages: sent,
        } => Fields::new()
            .with("system", &system.to_string())
            .value("messages", messages(sent)),
        Event::ModelStream { kind, text, last } => Fields::new()
            .with("kind", &stream(*kind))
            .with("text", &text.to_string())
            .with("last", last),
        Event::PostModelCall {
            label,
            model,
            reply,
            stop: reason,
            call,
        } => Fields::new()
            .with("label", &label.to_string())
            .with("model", &model.to_string())
            .with("reply", *reply)
            .value("call", sdk::spend::call_json(call))
            .with("stop", &stop(*reason)),
        _ => return tool_input(event),
    };
    fields.done()
}

fn subagent(event: &Event) -> Value {
    let fields = match event {
        Event::SubagentStart {
            agent,
            thread,
            task,
            fork,
            args,
            root,
            messages: started,
        } => Fields::new()
            .with("agent", &agent.to_string())
            .with("thread", &thread.to_string())
            .with("task", &task.to_string())
            .with("fork", fork)
            .with("args", *args)
            .with("root", &root.to_string())
            .value("messages", messages(started)),
        Event::SubagentStop {
            agent,
            thread,
            ok,
            stopped,
            kept,
            report,
            messages: said,
        } => Fields::new()
            .with("agent", &agent.to_string())
            .with("thread", &thread.to_string())
            .with("ok", ok)
            .with("stopped", stopped)
            .with("kept", kept)
            .with("report", &report.to_string())
            .value("messages", messages(said)),
        _ => Fields::new(),
    };
    fields.done()
}

fn tool_input(event: &Event) -> Value {
    let fields = match event {
        Event::PreToolBatch { calls } => {
            Fields::new().value("calls", Value::Array(calls.iter().map(attempt).collect()))
        }
        Event::PreToolUse {
            attempt: asked,
            past: before,
        } => Fields::new()
            .value("attempt", attempt(asked))
            .value("past", Value::Array(before.iter().map(past).collect())),
        Event::PostToolUse { past: done, text } => Fields::new()
            .value("past", past(done))
            .with("text", &text.to_string()),
        Event::StepEnd { reading: read } => return reading(read),
        Event::Stop { answer } => Fields::new().with("answer", &answer.to_string()),
        _ => return ending_input(event),
    };
    fields.done()
}

fn ending_input(event: &Event) -> Value {
    let fields = match event {
        Event::TurnEnd {
            outcome,
            began_ms,
            asked,
            first_edit_ms,
            calls,
        } => Fields::new()
            .value("outcome", ending(outcome))
            .value("beganMs", Value::Number(*began_ms as f64))
            .with("asked", asked)
            .value(
                "firstEditMs",
                first_edit_ms.map_or(Value::Null, |ms| Value::Number(ms as f64)),
            )
            .value(
                "calls",
                Value::Array(calls.iter().map(sdk::spend::call_json).collect()),
            ),
        Event::ContextFull { used, window } => {
            Fields::new().with("used", used).with("window", window)
        }
        Event::Compact { focus, window } => Fields::new()
            .with("focus", &focus.to_string())
            .value("usage", Fields::new().with("window", window).done()),
        _ => Fields::new(),
    };
    fields.done()
}
