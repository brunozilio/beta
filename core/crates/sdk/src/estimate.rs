use crate::turn::{Block, Message};

const BYTES_PER_TOKEN: u64 = 4;
const IMAGE_TOKENS: u64 = 1_500;

pub fn estimate(messages: &[Message]) -> u64 {
    let blocks = messages.iter().flat_map(|message| &message.blocks);
    blocks.map(tokens).sum()
}

fn tokens(block: &Block) -> u64 {
    let bytes = match block {
        Block::Image(_) => return IMAGE_TOKENS,
        Block::Text(text) | Block::Reminder(text) => text.len(),
        Block::ToolUse { name, input, .. } => name.len() + input.to_json().len(),
        Block::ToolResult {
            content, images, ..
        } => {
            let pictures = images.as_ref().map_or(0, Vec::len) as u64;
            return text_tokens(content.len()) + pictures * IMAGE_TOKENS;
        }
        Block::Thinking { text, .. } => text.len(),
        Block::Native { item, .. } => item.to_json().len(),
    };
    text_tokens(bytes)
}

pub fn text_tokens(bytes: usize) -> u64 {
    (bytes as u64).div_ceil(BYTES_PER_TOKEN)
}

pub fn head(text: &str, bytes: usize) -> String {
    if text.len() <= bytes {
        return text.to_string();
    }
    let mut end = bytes;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{} ... [{} more bytes]", &text[..end], text.len() - end)
}

#[cfg(test)]
mod tests;
