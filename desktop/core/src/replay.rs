//! A resumed session as the transcript draws it, from its saved messages.

use crate::transcript::{Call, Item, summary};
use sdk::{Block, Message, Role};

fn said(message: &Message) -> Option<String> {
    message.blocks.iter().find_map(|block| match block {
        Block::Text(text) if message.role == Role::User => Some(text.clone()),
        _ => None,
    })
}

pub fn items(messages: &[Message], tallies: &[(usize, String)]) -> Vec<Item> {
    let mut items = Vec::new();
    let mut calls: Vec<(String, usize)> = Vec::new();
    for (at, message) in messages.iter().enumerate() {
        if let Some(text) = said(message) {
            items.push(Item::User(text));
        }
        for block in &message.blocks {
            match (message.role, block) {
                (Role::Assistant, Block::Text(text)) => items.push(Item::Text(text.clone())),
                (Role::Assistant, Block::Thinking { text, .. }) if !text.trim().is_empty() => {
                    items.push(Item::Thinking(text.clone()));
                }
                (_, Block::ToolUse { id, name, input }) => {
                    calls.push((id.clone(), items.len()));
                    items.push(Item::Call(Call {
                        summary: summary(name, input),
                        name: name.clone(),
                        preview: None,
                        outcome: None,
                    }));
                }
                (
                    _,
                    Block::ToolResult {
                        id,
                        content,
                        is_error,
                        ..
                    },
                ) => {
                    let place = calls
                        .iter()
                        .find(|(called, _)| called == id)
                        .map(|each| each.1);
                    if let Some(Item::Call(call)) = place.and_then(|place| items.get_mut(place)) {
                        call.outcome = Some((!is_error, content.clone()));
                    }
                }
                _ => {}
            }
        }
        if let Some((_, tally)) = tallies.iter().find(|(after, _)| *after == at) {
            items.push(Item::Note(tally.clone()));
        }
    }
    items
}

#[cfg(test)]
mod tests;
