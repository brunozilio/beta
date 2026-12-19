use super::{CLOSE, OPEN, Veil};
use json::Value;
use sdk::{Block, Message};
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

const LONGEST_CODE: usize = 32;

pub fn hidden(veil: &Veil, messages: &[Message]) -> Vec<Message> {
    let block = |block: &Block| match block {
        Block::Text(text) => Block::Text(veil.hide(text)),
        Block::Reminder(text) => Block::Reminder(veil.hide(text)),
        Block::ToolUse { id, name, input } => Block::ToolUse {
            id: id.clone(),
            name: name.clone(),
            input: walked(input, &|text| veil.hide(text)),
        },
        Block::ToolResult {
            id,
            content,
            is_error,
            images,
        } => Block::ToolResult {
            id: id.clone(),
            content: veil.hide(content),
            is_error: *is_error,
            images: images.clone(),
        },
        other => other.clone(),
    };
    let message = |message: &Message| Message {
        role: message.role,
        blocks: message.blocks.iter().map(block).collect(),
    };
    messages.iter().map(message).collect()
}

pub fn revealed_input(veil: &Veil, input: &str) -> Option<String> {
    if !input.contains(OPEN) {
        return None;
    }
    let value = json::parse(input).ok()?;
    Some(walked(&value, &|text| veil.reveal(text)).to_json())
}

fn walked(value: &Value, change: &dyn Fn(&str) -> String) -> Value {
    match value {
        Value::String(text) => Value::String(change(text)),
        Value::Array(items) => {
            Value::Array(items.iter().map(|item| walked(item, change)).collect())
        }
        Value::Object(pairs) => Value::Object(
            pairs
                .iter()
                .map(|(key, item)| (key.clone(), walked(item, change)))
                .collect(),
        ),
        other => other.clone(),
    }
}

#[derive(Default)]
pub struct Held(Mutex<HashMap<String, String>>);

impl Held {
    pub fn piece(&self, veil: &Veil, stream: &str, piece: &str, last: bool) -> Option<String> {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = held.entry(stream.to_string()).or_default();
        if kept.is_empty() && !piece.contains(OPEN) {
            return None;
        }
        kept.push_str(piece);
        let cut = if last { kept.len() } else { open_tail(kept) };
        let ready: String = kept.drain(..cut).collect();
        if kept.is_empty() {
            held.remove(stream);
        }
        Some(veil.reveal(&ready))
    }
}

fn open_tail(text: &str) -> usize {
    match text.rfind(OPEN) {
        Some(at) if !text[at..].contains(CLOSE) && text.len() - at <= LONGEST_CODE => at,
        _ => text.len(),
    }
}

#[cfg(test)]
mod tests;
