use json::Value;
use sdk::{Block, Content, Message, Role};

const DONE: &str = "stop";

fn object(fields: Vec<(&str, Value)>) -> Value {
    Value::Object(
        fields
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

fn said(content: &str) -> Value {
    object(vec![("type", text("text")), ("content", text(content))])
}

fn part(block: &Block) -> Option<Value> {
    match block {
        Block::Text(words) | Block::Reminder(words) => Some(said(words)),
        Block::Image(image) => Some(said(&format!("[image {}]", image.media_type))),
        Block::Thinking { text: thought, .. } if !thought.is_empty() => Some(object(vec![
            ("type", text("reasoning")),
            ("content", text(thought)),
        ])),
        Block::ToolUse { id, name, input } => Some(object(vec![
            ("type", text("tool_call")),
            ("id", text(id)),
            ("name", text(name)),
            ("arguments", input.clone()),
        ])),
        Block::ToolResult { id, .. } => Some(object(vec![
            ("type", text("tool_call_response")),
            ("id", text(id)),
        ])),
        Block::Thinking { .. } | Block::Native { .. } => None,
    }
}

fn parts(blocks: &[Block]) -> Value {
    Value::Array(blocks.iter().filter_map(part).collect())
}

fn role(message: &Message) -> &'static str {
    let answers = |block: &Block| matches!(block, Block::ToolResult { .. });
    match message.role {
        Role::Assistant => "assistant",
        Role::User if message.blocks.iter().all(answers) => "tool",
        Role::User => "user",
    }
}

fn message(role: &str, parts: Value) -> Value {
    object(vec![("role", text(role)), ("parts", parts)])
}

fn answer(parts: Value, finish: &str) -> Value {
    object(vec![
        ("role", text("assistant")),
        ("parts", parts),
        ("finish_reason", text(finish)),
    ])
}

fn finish_reason(finish: Option<&str>) -> &str {
    match finish {
        None | Some("end_turn") => DONE,
        Some("tool_use") => "tool_call",
        Some("max_tokens") => "length",
        Some("refusal") => "content_filter",
        Some(other) => other,
    }
}

fn listed(value: Value) -> String {
    Value::Array(vec![value]).to_json()
}

pub fn attributes(content: &Content, finish: Option<&str>) -> Vec<(&'static str, String)> {
    match content {
        Content::Agent {
            prompt,
            answer: said_back,
        } => vec![
            (
                "gen_ai.input.messages",
                listed(message("user", Value::Array(vec![said(prompt)]))),
            ),
            (
                "gen_ai.output.messages",
                listed(answer(Value::Array(vec![said(said_back)]), DONE)),
            ),
        ],
        Content::Chat {
            system,
            messages,
            reply,
        } => {
            let mut sent = Vec::new();
            if let Some(system) = system {
                let instructions = Value::Array(vec![said(system)]);
                sent.push(("gen_ai.system_instructions", instructions.to_json()));
            }
            let each = |each: &Message| message(role(each), parts(&each.blocks));
            let input = Value::Array(messages.iter().map(each).collect());
            sent.push(("gen_ai.input.messages", input.to_json()));
            let output = answer(parts(reply), finish_reason(finish));
            sent.push(("gen_ai.output.messages", listed(output)));
            sent
        }
        Content::Tool { arguments, result } => vec![
            ("gen_ai.tool.call.arguments", arguments.to_json()),
            ("gen_ai.tool.call.result", result.clone()),
        ],
    }
}

#[cfg(test)]
mod tests;
