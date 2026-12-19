use super::ORIGIN;
use crate::ai_providers::jv::{Jv, Jx};
use crate::{arr, obj};
use json::Value;
use sdk::{Block, Image, Message, Turn};

fn image(image: &Image) -> Value {
    obj! {
        "type" => "image",
        "source" => obj! { "type" => "base64", "media_type" => &image.media_type, "data" => &image.data },
    }
}

fn tool_result(id: &str, content: &str, is_error: bool, images: &Option<Vec<Image>>) -> Value {
    let content = match images {
        Some(images) => {
            let mut parts = vec![obj! { "type" => "text", "text" => content }];
            parts.extend(images.iter().map(image));
            Value::Array(parts)
        }
        None => content.jx(),
    };
    obj! { "type" => "tool_result", "tool_use_id" => id, "content" => content, "is_error" => is_error }
}

fn part(block: &Block) -> Value {
    match block {
        Block::Text(text) | Block::Reminder(text) => obj! { "type" => "text", "text" => text },
        Block::Image(found) => image(found),
        Block::ToolResult {
            id,
            content,
            is_error,
            images,
        } => tool_result(id, content, *is_error, images),
        Block::Thinking { text, payload, .. } => {
            obj! { "type" => "thinking", "thinking" => text, "signature" => payload.clone().unwrap_or_default() }
        }
        Block::ToolUse { id, name, input } => {
            obj! { "type" => "tool_use", "id" => id, "name" => name, "input" => input.clone() }
        }
        Block::Native { item, .. } => item.clone(),
    }
}

fn kept(block: &Block) -> bool {
    match block {
        Block::Thinking {
            payload, origin, ..
        } => origin.as_deref() == Some(ORIGIN) && payload.is_some(),
        Block::Native { origin, .. } => origin == ORIGIN,
        _ => true,
    }
}

fn message(message: &Message) -> Option<Value> {
    let content: Vec<Value> = message
        .blocks
        .iter()
        .filter(|b| kept(b))
        .map(part)
        .collect();
    if content.is_empty() {
        return None;
    }
    let role = match message.role {
        sdk::Role::User => "user",
        sdk::Role::Assistant => "assistant",
    };
    Some(obj! { "role" => role, "content" => content })
}

pub fn body(turn: &Turn) -> Value {
    let mut sent = obj! {
        "model" => &turn.model,
        "max_tokens" => turn.max_tokens,
        "stream" => true,
        "thinking" => obj! { "type" => "adaptive", "display" => "summarized" },
        "output_config" => obj! { "effort" => &turn.effort },
        "system" => arr![obj! { "type" => "text", "text" => &turn.system }],
        "messages" => turn.messages.iter().filter_map(message).collect::<Vec<_>>(),
    };
    if !turn.tools.is_empty() {
        let tools = turn.tools.iter().map(|tool| {
            obj! { "name" => &tool.name, "description" => &tool.description, "input_schema" => tool.schema.clone() }
        });
        sent.set("tools", Value::Array(tools.collect()));
    }
    sent
}

pub fn cache_marks(body: &mut Value, mark: Option<&Value>) {
    let Some(mark) = mark else { return };
    body.set("cache_control", mark.clone());
    for key in ["system", "tools"] {
        let last = match body.field_mut(key) {
            Some(Value::Array(list)) => list.last_mut().filter(|last| last.is_object()),
            _ => None,
        };
        if let Some(last) = last {
            last.set("cache_control", mark.clone());
        }
    }
}

#[cfg(test)]
mod tests;
