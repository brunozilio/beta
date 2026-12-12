use super::{ORIGIN, SKIP_SIGNATURE, level};
use crate::ai_providers::jv::{Jv, Jx};
use crate::{arr, obj};
use json::Value;
use sdk::{Block, Image, Message, Role, ToolSpec, Turn};

fn clean(schema: &Value) -> Value {
    match schema {
        Value::Array(items) => Value::Array(items.iter().map(clean).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .filter(|(key, _)| !key.starts_with('$'))
                .map(|(key, value)| (key.clone(), clean(value)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn declaration(tool: &ToolSpec) -> Value {
    let mut schema = match clean(&tool.schema) {
        cleaned if cleaned.is_object() => cleaned,
        _ => Value::Object(Vec::new()),
    };
    schema.set("type", "object".jx());
    let empty = schema
        .at("properties")
        .as_object()
        .is_none_or(<[_]>::is_empty);
    if empty {
        let placeholder = obj! {
            "_placeholder" => obj! { "type" => "boolean", "description" => "Placeholder. Always pass true." },
        };
        schema.set("properties", placeholder);
    }
    obj! { "name" => &tool.name, "description" => &tool.description, "parametersJsonSchema" => schema }
}

fn inline(image: &Image) -> Value {
    obj! { "inlineData" => obj! { "mimeType" => &image.media_type, "data" => &image.data } }
}

fn answer(id: &str, content: &str, is_error: bool, names: &[(String, String)]) -> Value {
    let name = names
        .iter()
        .find(|(known, _)| known == id)
        .map_or("unknown", |(_, name)| name.as_str());
    let response = if is_error {
        obj! { "error" => content }
    } else {
        obj! { "output" => content }
    };
    obj! { "functionResponse" => obj! { "id" => id, "name" => name, "response" => response } }
}

fn user(message: &Message, names: &[(String, String)]) -> Vec<Value> {
    let mut parts = Vec::new();
    for block in &message.blocks {
        match block {
            Block::Text(text) | Block::Reminder(text) if !text.is_empty() => {
                parts.push(obj! { "text" => text });
            }
            Block::Image(image) => parts.push(inline(image)),
            Block::ToolResult {
                id,
                content,
                is_error,
                images,
            } => {
                parts.push(answer(id, content, *is_error, names));
                parts.extend(images.iter().flatten().map(inline));
            }
            _ => {}
        }
    }
    parts
}

fn model(message: &Message) -> Vec<Value> {
    let mut parts = Vec::new();
    let mut pending: Option<String> = None;
    let mut called = false;
    for block in &message.blocks {
        match block {
            Block::Thinking {
                text,
                payload,
                origin,
            } if origin.as_deref() == Some(ORIGIN) => {
                if text.is_empty() {
                    pending = payload.clone();
                } else {
                    let signature = payload.as_deref().unwrap_or(SKIP_SIGNATURE);
                    parts.push(
                        obj! { "thought" => true, "text" => text, "thoughtSignature" => signature },
                    );
                }
            }
            Block::Text(text) if !text.is_empty() => {
                let mut part = obj! { "text" => text };
                if let Some(signature) = pending.take() {
                    part.set("thoughtSignature", signature.jx());
                }
                parts.push(part);
            }
            Block::Native { origin, item } if origin == ORIGIN => parts.push(item.clone()),
            Block::ToolUse { id, name, input } => {
                let call = obj! { "id" => id, "name" => name, "args" => input.clone() };
                let mut part = obj! { "functionCall" => call };
                match pending.take() {
                    Some(signature) => part.set("thoughtSignature", signature.jx()),
                    None if !called => part.set("thoughtSignature", SKIP_SIGNATURE.jx()),
                    None => {}
                }
                called = true;
                parts.push(part);
            }
            _ => {}
        }
    }
    parts
}

fn contents(messages: &[Message]) -> Vec<Value> {
    let names: Vec<(String, String)> = messages
        .iter()
        .flat_map(|message| &message.blocks)
        .filter_map(|block| match block {
            Block::ToolUse { id, name, .. } => Some((id.clone(), name.clone())),
            _ => None,
        })
        .collect();
    let mut listed: Vec<(&str, Vec<Value>)> = messages
        .iter()
        .map(|message| match message.role {
            Role::User => ("user", user(message, &names)),
            Role::Assistant => ("model", model(message)),
        })
        .filter(|(_, parts)| !parts.is_empty())
        .collect();
    if listed.last().is_none_or(|(role, _)| *role != "user") {
        listed.push(("user", vec![obj! { "text" => "Continue." }]));
    }
    listed
        .into_iter()
        .map(|(role, parts)| obj! { "role" => role, "parts" => parts })
        .collect()
}

pub fn body(turn: &Turn, request_id: &str) -> Value {
    let thinking = obj! { "includeThoughts" => true, "thinkingLevel" => level(&turn.effort) };
    let mut inner = obj! {
        "contents" => contents(&turn.messages),
        "generationConfig" => obj! { "maxOutputTokens" => turn.max_tokens, "thinkingConfig" => thinking },
        "sessionId" => &turn.conversation,
    };
    if !turn.system.trim().is_empty() {
        let instruction =
            obj! { "role" => "user", "parts" => arr![obj! { "text" => &turn.system }] };
        inner.set("systemInstruction", instruction);
    }
    if !turn.tools.is_empty() {
        let declared: Vec<Value> = turn.tools.iter().map(declaration).collect();
        inner.set("tools", arr![obj! { "functionDeclarations" => declared }]);
    }
    obj! { "model" => &turn.model, "project" => "", "requestId" => request_id, "request" => inner }
}

#[cfg(test)]
mod tests;
