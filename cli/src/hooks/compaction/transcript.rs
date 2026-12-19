use crate::prompts::{SUMMARIZE, SUMMARIZER};
use sdk::{Block, Message, Role};

const BYTES_PER_TOKEN: u64 = 4;
const RESULT_BYTES: usize = 2_000;

pub fn user(block: Block) -> Message {
    Message {
        role: Role::User,
        blocks: vec![block],
    }
}

pub fn asking(older: &[Message], instructions: &str) -> Vec<Message> {
    let mut messages = older.to_vec();
    let asked = Block::Reminder(instructions.to_string());
    match messages.last_mut() {
        Some(last) if last.role == Role::User => last.blocks.push(asked),
        _ => messages.push(user(asked)),
    }
    messages
}

pub fn prompt(older: &[Message], budget: u64, focus: Option<&str>) -> String {
    let mut lines: Vec<(bool, String)> = older.iter().map(rendered).collect();
    let mut size: usize = lines.iter().map(|(_, line)| line.len()).sum();
    let limit = usize::try_from(budget.saturating_mul(BYTES_PER_TOKEN)).unwrap_or(usize::MAX);
    let mut omitted = 0;
    for (asked, line) in &mut lines {
        if size <= limit || budget == 0 {
            break;
        }
        if !*asked {
            size -= line.len();
            line.clear();
            omitted += 1;
        }
    }
    let kept: Vec<&str> = lines
        .iter()
        .map(|(_, line)| line.as_str())
        .filter(|line| !line.is_empty())
        .collect();
    let mut text = format!("{}\n\n{SUMMARIZE}", kept.join("\n\n"));
    if omitted > 0 {
        text.push_str(&format!(
            "\n\n{omitted} older messages were left out to fit the context window."
        ));
    }
    focused(&mut text, focus);
    text
}

pub fn instructions(focus: Option<&str>) -> String {
    let mut text = format!("{SUMMARIZER}\n\n{SUMMARIZE}");
    focused(&mut text, focus);
    text
}

fn focused(text: &mut String, focus: Option<&str>) {
    if let Some(focus) = focus.filter(|focus| !focus.trim().is_empty()) {
        text.push_str(&format!(
            "\n\nThe user asked the summary to focus on: {focus}"
        ));
    }
}

fn rendered(message: &Message) -> (bool, String) {
    let asked = message.role == Role::User
        && message
            .blocks
            .iter()
            .any(|block| matches!(block, Block::Text(_)));
    let role = match message.role {
        Role::User => "user",
        Role::Assistant => "assistant",
    };
    let parts: Vec<String> = message.blocks.iter().filter_map(shown).collect();
    (asked, format!("{role}: {}", parts.join("\n")))
}

fn shown(block: &Block) -> Option<String> {
    match block {
        Block::Text(text) | Block::Reminder(text) => Some(text.clone()),
        Block::Image(_) => Some("[image]".to_string()),
        Block::ToolUse { name, input, .. } => Some(format!("[calls {name} {}]", input.to_json())),
        Block::ToolResult {
            content, is_error, ..
        } => {
            let label = if *is_error { "failed" } else { "result" };
            let text = sdk::estimate::head(content, RESULT_BYTES);
            Some(format!("[{label}] {text}"))
        }
        Block::Thinking { .. } | Block::Native { .. } => None,
    }
}

#[cfg(test)]
mod tests;
