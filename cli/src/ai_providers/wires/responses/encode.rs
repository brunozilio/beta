use super::ORIGIN;
use crate::ai_providers::jv::{Jv, Jx};
use crate::ai_providers::wires::common::{TOOL_SEARCH, data_url, loaded_names};
use crate::{arr, obj};
use json::Value;
use sdk::{Block, Image, Message, Role, ToolSpec, Turn};

pub fn tool(spec: &ToolSpec) -> Value {
    obj! {
        "type" => "function",
        "name" => &spec.name,
        "description" => &spec.description,
        "parameters" => spec.schema.clone(),
        "strict" => false,
    }
}

#[derive(Default)]
struct Loaded {
    after: Vec<(String, Vec<Value>)>,
    names: Vec<String>,
}

fn loaded(turn: &Turn) -> Loaded {
    let blocks: Vec<&Block> = turn.messages.iter().flat_map(|m| &m.blocks).collect();
    let searches: Vec<&str> = blocks
        .iter()
        .filter_map(|block| match block {
            Block::ToolUse { id, name, .. } if name == TOOL_SEARCH => Some(id.as_str()),
            _ => None,
        })
        .collect();
    let mut found = Loaded::default();
    for block in blocks {
        let Block::ToolResult {
            id,
            content,
            is_error: false,
            images: None,
        } = block
        else {
            continue;
        };
        if !searches.contains(&id.as_str()) {
            continue;
        }
        let tools = load_tools(turn, content, &mut found.names);
        if !tools.is_empty() {
            found.after.push((id.clone(), tools));
        }
    }
    found
}

fn load_tools(turn: &Turn, content: &str, names: &mut Vec<String>) -> Vec<Value> {
    let mut tools = Vec::new();
    for name in loaded_names(content) {
        let Some(spec) = turn.tools.iter().find(|spec| spec.name == name) else {
            continue;
        };
        if !names.contains(&spec.name) {
            names.push(spec.name.clone());
            tools.push(tool(spec));
        }
    }
    tools
}

fn input_image(image: &Image) -> Value {
    obj! { "type" => "input_image", "image_url" => data_url(&image.media_type, &image.data), "detail" => "auto" }
}

fn error_text(content: &str, is_error: bool) -> String {
    if is_error {
        format!("Error: {content}")
    } else {
        content.to_string()
    }
}

fn items(message: &Message, found: &Loaded) -> Vec<Value> {
    let mut out = Vec::new();
    let mut text = String::new();
    for block in &message.blocks {
        match block {
            Block::Text(piece) => text.push_str(piece),
            Block::Reminder(piece) if text.is_empty() => text.push_str(piece),
            Block::Reminder(piece) => text.push_str(&format!("\n\n{piece}")),
            Block::Thinking {
                origin, payload, ..
            } if origin.as_deref() != Some(ORIGIN) || payload.is_none() => {}
            Block::Native { origin, .. } if origin != ORIGIN => {}
            _ => {
                flush(message.role, &mut text, &mut out);
                out.extend(item(block, found));
            }
        }
    }
    flush(message.role, &mut text, &mut out);
    out
}

fn flush(role: Role, text: &mut String, out: &mut Vec<Value>) {
    if text.is_empty() {
        return;
    }
    let (role, kind) = match role {
        Role::User => ("user", "input_text"),
        Role::Assistant => ("assistant", "output_text"),
    };
    let content = arr![obj! { "type" => kind, "text" => std::mem::take(text) }];
    out.push(obj! { "type" => "message", "role" => role, "content" => content });
}

fn item(block: &Block, found: &Loaded) -> Vec<Value> {
    match block {
        Block::Image(image) => vec![
            obj! { "type" => "message", "role" => "user", "content" => arr![input_image(image)] },
        ],
        Block::Thinking { payload, .. } => vec![
            obj! { "type" => "reasoning", "summary" => Vec::<Value>::new(), "encrypted_content" => payload.clone() },
        ],
        Block::Native { item, .. } => vec![item.clone()],
        Block::ToolUse { id, name, input } => vec![
            obj! { "type" => "function_call", "call_id" => id, "name" => name, "arguments" => input.to_json() },
        ],
        Block::ToolResult {
            id,
            content,
            is_error,
            images,
        } => tool_output(id, content, *is_error, images, found),
        Block::Text(_) | Block::Reminder(_) => Vec::new(),
    }
}

fn tool_output(
    id: &str,
    content: &str,
    is_error: bool,
    images: &Option<Vec<Image>>,
    found: &Loaded,
) -> Vec<Value> {
    let shown = error_text(content, is_error);
    if let Some(images) = images {
        let mut output = vec![obj! { "type" => "input_text", "text" => shown }];
        output.extend(images.iter().map(input_image));
        return vec![
            obj! { "type" => "function_call_output", "call_id" => id, "output" => output },
        ];
    }
    let mut out =
        vec![obj! { "type" => "function_call_output", "call_id" => id, "output" => shown }];
    if let Some((_, tools)) = found.after.iter().find(|(known, _)| known == id) {
        out.push(
            obj! { "type" => "additional_tools", "role" => "developer", "tools" => tools.clone() },
        );
    }
    out
}

pub fn collapsed(effort: &str) -> &str {
    if effort == "low" || effort == "medium" {
        effort
    } else {
        "high"
    }
}

pub fn body(turn: &Turn) -> Value {
    let found = loaded(turn);
    let mut sent = obj! {
        "model" => &turn.model,
        "instructions" => &turn.system,
        "input" => turn.messages.iter().flat_map(|m| items(m, &found)).collect::<Vec<_>>(),
        "reasoning" => obj! { "effort" => collapsed(&turn.effort), "summary" => "auto" },
        "store" => false,
        "stream" => true,
        "include" => arr!["reasoning.encrypted_content"],
    };
    if !turn.tools.is_empty() {
        let tools = turn
            .tools
            .iter()
            .filter(|spec| !found.names.contains(&spec.name))
            .map(tool)
            .collect::<Vec<_>>();
        sent.set("tools", Value::Array(tools));
        sent.set("tool_choice", "auto".jx());
        sent.set("parallel_tool_calls", true.jx());
    }
    sent
}

#[cfg(test)]
mod tests;
