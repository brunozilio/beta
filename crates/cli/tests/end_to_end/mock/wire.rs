use super::scenarios::{Part, reply};
use json::Value;
use sdk::{Block, Event, Frame, StopReason, Turn, Usage};

pub fn line(key: &str, value: Value) -> Value {
    Value::Object(vec![(key.to_string(), value)])
}

fn words(key: &str, text: &str, lines: &mut Vec<Value>) {
    for word in text.split_inclusive(' ') {
        lines.push(line(key, Value::String(word.to_string())));
    }
}

pub fn lines(turn: &Turn) -> Vec<Value> {
    let mut lines = Vec::new();
    for (at, part) in reply(turn).iter().enumerate() {
        match part {
            Part::Think(text) => words("thinking", text, &mut lines),
            Part::Say(text) => words("text", text, &mut lines),
            Part::Call(name, input) => lines.push(Value::Object(vec![
                ("call".to_string(), Value::String((*name).to_string())),
                (
                    "id".to_string(),
                    Value::String(format!("call-{}-{at}", turn.messages.len())),
                ),
                (
                    "input".to_string(),
                    json::parse(&input.replace("{session}", &turn.conversation))
                        .unwrap_or(Value::Null),
                ),
            ])),
        }
    }
    let output = lines.len() as f64;
    let input = (turn.system.len() / 4 + turn.messages.len() * 40) as f64;
    lines.push(line(
        "usage",
        Value::Array(vec![Value::Number(input), Value::Number(output)]),
    ));
    lines.push(line("done", Value::Bool(true)));
    lines
}

fn text_of(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_string)
}

pub fn events(frame: &Frame) -> Vec<Event> {
    let Frame::Json(value) = frame else {
        return Vec::new();
    };
    if let Some(piece) = text_of(value, "text") {
        return vec![Event::Text(piece)];
    }
    if let Some(piece) = text_of(value, "thinking") {
        return vec![Event::Thinking(piece)];
    }
    if let Some(name) = text_of(value, "call") {
        let block = Block::ToolUse {
            id: text_of(value, "id").unwrap_or_default(),
            name,
            input: value.get("input").cloned().unwrap_or(Value::Null),
        };
        return vec![Event::Block(block), Event::Stop(StopReason::ToolUse)];
    }
    if let Some([input, output]) = value.get("usage").and_then(Value::as_array) {
        let count = |value: &Value| value.as_f64().map(|number| number as u64);
        return vec![Event::Usage(Usage {
            input: count(input),
            output: count(output),
            ..Usage::default()
        })];
    }
    vec![Event::Done]
}
