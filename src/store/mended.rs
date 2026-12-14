use sdk::transcript::message_from;
use sdk::{Block, Message};

pub(super) struct Kept {
    pub messages: Vec<Message>,
    pub torn: bool,
}

pub(super) fn kept(text: &str, each: impl Fn(Message) -> Message) -> Result<Kept, String> {
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let mut messages = Vec::with_capacity(lines.len());
    let mut torn = false;
    for (at, line) in lines.iter().enumerate() {
        match json::parse(line).and_then(|value| message_from(&value)) {
            Ok(message) => messages.push(each(message)),
            Err(_) if at + 1 == lines.len() => torn = true,
            Err(problem) => {
                return Err(format!(
                    "line {} of the conversation cannot be read ({problem}); fix or delete that line",
                    at + 1
                ));
            }
        }
    }
    while torn && unpaired(&messages) {
        messages.pop();
    }
    Ok(Kept { messages, torn })
}

fn calls(message: &Message) -> Vec<&str> {
    let blocks = message.blocks.iter();
    let ids = blocks.filter_map(|block| match block {
        Block::ToolUse { id, .. } => Some(id.as_str()),
        _ => None,
    });
    ids.collect()
}

fn results(message: &Message) -> Vec<&str> {
    let blocks = message.blocks.iter();
    let ids = blocks.filter_map(|block| match block {
        Block::ToolResult { id, .. } => Some(id.as_str()),
        _ => None,
    });
    ids.collect()
}

fn unpaired(messages: &[Message]) -> bool {
    let Some((last, before)) = messages.split_last() else {
        return false;
    };
    if !calls(last).is_empty() {
        return true;
    }
    let made = before.last().map(calls).unwrap_or_default();
    results(last).iter().any(|id| !made.contains(id))
}

#[cfg(test)]
mod tests;
