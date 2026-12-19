use crate::ai_providers::jv::{Jv, Jx};
use crate::ai_providers::wires::common::{data_url, text_of, tool_uses};
use crate::obj;
use json::Value;
use sdk::{Block, Image, Message, Role, Turn};

fn user(message: &Message, messages: &mut Vec<Value>) {
    let mut text = String::new();
    let mut images: Vec<&Image> = Vec::new();
    for block in &message.blocks {
        match block {
            Block::ToolResult {
                id,
                content,
                is_error,
                images: found,
            } => {
                let shown = if *is_error {
                    format!("Error: {content}")
                } else {
                    content.clone()
                };
                messages.push(obj! { "role" => "tool", "tool_call_id" => id, "content" => shown });
                images.extend(found.iter().flatten());
            }
            Block::Text(piece) => text.push_str(piece),
            Block::Reminder(piece) if text.is_empty() => text.push_str(piece),
            Block::Reminder(piece) => text.push_str(&format!("\n\n{piece}")),
            Block::Image(image) => images.push(image),
            _ => {}
        }
    }
    if images.is_empty() {
        if !text.is_empty() {
            messages.push(obj! { "role" => "user", "content" => text });
        }
        return;
    }
    let mut parts = Vec::new();
    if !text.is_empty() {
        parts.push(obj! { "type" => "text", "text" => text });
    }
    for image in images {
        let url = data_url(&image.media_type, &image.data);
        parts.push(obj! { "type" => "image_url", "image_url" => obj! { "url" => url } });
    }
    messages.push(obj! { "role" => "user", "content" => parts });
}

fn assistant(message: &Message) -> Value {
    let calls: Vec<Value> = tool_uses(&message.blocks)
        .map(|(id, name, input)| {
            let arguments = if *input == Value::Null {
                "{}".to_string()
            } else {
                input.to_json()
            };
            obj! {
                "id" => id,
                "type" => "function",
                "function" => obj! { "name" => name, "arguments" => arguments },
            }
        })
        .collect();
    let text = text_of(&message.blocks);
    let content = if text.is_empty() {
        Value::Null
    } else {
        text.jx()
    };
    let mut turn = obj! { "role" => "assistant", "content" => content };
    if !calls.is_empty() {
        turn.set("tool_calls", Value::Array(calls));
    }
    turn
}

pub fn body(turn: &Turn) -> Value {
    let mut messages = Vec::new();
    if !turn.system.is_empty() {
        messages.push(obj! { "role" => "system", "content" => &turn.system });
    }
    for message in &turn.messages {
        match message.role {
            Role::User => user(message, &mut messages),
            Role::Assistant => messages.push(assistant(message)),
        }
    }
    let mut sent = obj! {
        "model" => &turn.model,
        "messages" => messages,
        "max_tokens" => turn.max_tokens,
        "stream" => true,
        "stream_options" => obj! { "include_usage" => true },
    };
    if !turn.tools.is_empty() {
        let tools = turn.tools.iter().map(|tool| {
            obj! {
                "type" => "function",
                "function" => obj! { "name" => &tool.name, "description" => &tool.description, "parameters" => tool.schema.clone() },
            }
        });
        sent.set("tools", Value::Array(tools.collect()));
    }
    sent
}

#[cfg(test)]
mod tests;
