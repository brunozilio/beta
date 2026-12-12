use crate::ai_providers::jv::{Jv, Jx};
use crate::{arr, obj};
use json::Value;
use sdk::{Block, Image, Message, Role, Turn};

fn result(id: &str, content: &str, is_error: bool) -> Value {
    let status = if is_error { "error" } else { "success" };
    obj! { "toolUseId" => id, "content" => arr![obj! { "text" => content }], "status" => status }
}

fn image_value(image: &Image) -> Value {
    let format = image
        .media_type
        .strip_prefix("image/")
        .unwrap_or(&image.media_type);
    let format = if format == "jpg" { "jpeg" } else { format };
    obj! { "format" => format, "source" => obj! { "bytes" => &image.data } }
}

fn user(model: &str, content: &str, images: Vec<Value>, results: Vec<Value>) -> Value {
    let mut input = obj! { "content" => content, "modelId" => model };
    if !images.is_empty() {
        input.set("images", Value::Array(images));
    }
    if !results.is_empty() {
        input.set("userInputMessageContext", obj! { "toolResults" => results });
    }
    obj! { "userInputMessage" => input }
}

fn message(message: &Message, model: &str) -> Value {
    let mut texts: Vec<&str> = Vec::new();
    let (mut images, mut results, mut calls) = (Vec::new(), Vec::new(), Vec::new());
    for block in &message.blocks {
        match block {
            Block::Text(text) | Block::Reminder(text) => texts.push(text),
            Block::Image(image) => images.push(image_value(image)),
            Block::ToolResult {
                id,
                content,
                is_error,
                images: found,
            } => {
                results.push(result(id, content, *is_error));
                images.extend(found.iter().flatten().map(image_value));
            }
            Block::ToolUse { id, name, input } => {
                calls.push(obj! { "toolUseId" => id, "name" => name, "input" => input.clone() });
            }
            _ => {}
        }
    }
    let content = texts.join("\n\n");
    if message.role == Role::User {
        return user(model, &content, images, results);
    }
    let mut reply = obj! { "content" => content };
    if !calls.is_empty() {
        reply.set("toolUses", Value::Array(calls));
    }
    obj! { "assistantResponseMessage" => reply }
}

fn open_with_system(messages: &mut [Value], system: &str) {
    let first = messages
        .iter_mut()
        .find_map(|each| each.field_mut("userInputMessage"));
    let Some(first) = first else { return };
    let text = first.text("content").to_string();
    let joined = if text.is_empty() {
        system.to_string()
    } else {
        format!("{system}\n\n{text}")
    };
    first.set("content", joined.jx());
}

fn with_tools(current: &mut Value, turn: &Turn) {
    let Some(input) = current.field_mut("userInputMessage") else {
        return;
    };
    if input.field_mut("userInputMessageContext").is_none() {
        input.set("userInputMessageContext", Value::Object(Vec::new()));
    }
    let tools = turn.tools.iter().map(|tool| {
        let schema = obj! { "json" => tool.schema.clone() };
        obj! { "toolSpecification" => obj! { "name" => &tool.name, "description" => &tool.description, "inputSchema" => schema } }
    });
    if let Some(context) = input.field_mut("userInputMessageContext") {
        context.set("tools", Value::Array(tools.collect()));
    }
}

pub fn body(turn: &Turn) -> Value {
    let mut messages: Vec<Value> = turn
        .messages
        .iter()
        .map(|each| message(each, &turn.model))
        .collect();
    if turn
        .messages
        .last()
        .is_none_or(|last| last.role != Role::User)
    {
        messages.push(user(&turn.model, "Continue.", Vec::new(), Vec::new()));
    }
    open_with_system(&mut messages, &turn.system);
    let mut current = messages.pop().unwrap_or(Value::Object(Vec::new()));
    if !turn.tools.is_empty() {
        with_tools(&mut current, turn);
    }
    let mut state = obj! { "chatTriggerType" => "MANUAL", "conversationId" => &turn.conversation, "currentMessage" => current };
    if !messages.is_empty() {
        state.set("history", Value::Array(messages));
    }
    obj! { "conversationState" => state, "output_config" => obj! { "effort" => &turn.effort } }
}

#[cfg(test)]
mod tests;
