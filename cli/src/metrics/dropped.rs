use super::transcript::Seen;
use sdk::{Block, Message};
use std::collections::HashSet;

pub fn dropped(
    old: &[Message],
    new: &[Message],
    ends: &[(usize, i64)],
    now: i64,
) -> Vec<(i64, Seen)> {
    let blocks = new.iter().flat_map(|message| &message.blocks);
    let kept: HashSet<&str> = blocks.filter_map(call_of).collect();
    let mut found = Vec::new();
    let mut from = 0;
    for &(end, at) in ends.iter().chain([&(old.len(), now)]) {
        let Some(segment) = old.get(from..end) else {
            continue;
        };
        from = end;
        let lost = segment.iter().filter(|message| !new.contains(message));
        let lost: Vec<Message> = lost.filter_map(|message| without(message, &kept)).collect();
        if !lost.is_empty() {
            found.push((at, Seen::read(&lost)));
        }
    }
    found
}

fn call_of(block: &Block) -> Option<&str> {
    match block {
        Block::ToolUse { id, .. } => Some(id),
        Block::ToolResult { id, .. } => Some(id),
        _ => None,
    }
}

fn without(message: &Message, kept: &HashSet<&str>) -> Option<Message> {
    let gone = |block: &&Block| call_of(block).is_none_or(|id| !kept.contains(id));
    let blocks: Vec<Block> = message.blocks.iter().filter(gone).cloned().collect();
    (!blocks.is_empty()).then_some(Message {
        role: message.role,
        blocks,
    })
}
