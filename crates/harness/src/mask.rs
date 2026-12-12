use crate::compact::{estimate, head};
use sdk::{Block, Message, Role};

const KEEP_TURNS: usize = 5;
const SMALL_BYTES: usize = 300;
const ERROR_BYTES: usize = 200;
const KEPT_TOOLS: [&str; 3] = ["Agent", "SendMessage", "Advisor"];

pub struct Plan<'a> {
    pub used: u64,
    pub from: u64,
    pub gain: u64,
    pub hidden: &'a str,
}

pub fn mask(messages: &mut [Message], plan: &Plan) -> u64 {
    if plan.used < plan.from {
        return 0;
    }
    let Some(cut) = cut(messages) else {
        return 0;
    };
    let names = names(&messages[..cut]);
    let mut older = messages[..cut].to_vec();
    for block in older.iter_mut().flat_map(|message| &mut message.blocks) {
        if let Some(masked) = hidden(block, &names, plan.hidden) {
            *block = masked;
        }
    }
    let freed = estimate(&messages[..cut]).saturating_sub(estimate(&older));
    if freed == 0 || freed < plan.gain {
        return 0;
    }
    messages[..cut].clone_from_slice(&older);
    freed
}

fn cut(messages: &[Message]) -> Option<usize> {
    let replies = messages.iter().enumerate().rev();
    let mut replies = replies.filter(|(_, message)| message.role == Role::Assistant);
    replies.nth(KEEP_TURNS - 1).map(|(at, _)| at)
}

fn names(messages: &[Message]) -> Vec<(&str, &str)> {
    let blocks = messages.iter().flat_map(|message| &message.blocks);
    blocks
        .filter_map(|block| match block {
            Block::ToolUse { id, name, .. } => Some((id.as_str(), name.as_str())),
            _ => None,
        })
        .collect()
}

fn hidden(block: &Block, names: &[(&str, &str)], text: &str) -> Option<Block> {
    let Block::ToolResult {
        id,
        content,
        is_error,
        images,
    } = block
    else {
        return None;
    };
    let name = names
        .iter()
        .find(|(call, _)| call == id)
        .map_or("a tool", |(_, name)| name);
    let pictures = images.as_ref().map_or(0, Vec::len);
    if KEPT_TOOLS.contains(&name) || (content.len() <= SMALL_BYTES && pictures == 0) {
        return None;
    }
    let content = if *is_error {
        head(content, ERROR_BYTES)
    } else {
        placeholder(name, content.chars().count(), pictures, text)
    };
    Some(Block::ToolResult {
        id: id.clone(),
        content,
        is_error: *is_error,
        images: None,
    })
}

fn placeholder(name: &str, chars: usize, pictures: usize, text: &str) -> String {
    let images = match pictures {
        0 => String::new(),
        1 => " and 1 image".to_string(),
        many => format!(" and {many} images"),
    };
    format!("[output of {name}: {chars} chars{images}; {text}]")
}

#[cfg(test)]
mod tests;
