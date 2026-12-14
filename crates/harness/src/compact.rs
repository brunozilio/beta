use sdk::{Block, Message, Prompts, Refusal, Role};

const BYTES_PER_TOKEN: u64 = 4;
const IMAGE_TOKENS: u64 = 1_500;
const RESULT_BYTES: usize = 2_000;
const CANCELLED: &str =
    "the compaction was cancelled and the conversation is unchanged; run /compact to try again";

pub type Summarizer<'s> = dyn FnMut(&[Message], &str) -> Result<String, Refusal> + 's;

#[derive(Clone, Copy)]
pub struct Plan<'a> {
    pub keep: u64,
    pub budget: u64,
    pub focus: Option<&'a str>,
    pub texts: &'a Prompts,
    pub shared: bool,
    pub cancelled: &'a dyn Fn() -> bool,
}

pub fn shrink(
    messages: &mut Vec<Message>,
    plan: &Plan,
    ask: &mut Summarizer,
) -> Result<bool, Refusal> {
    let Some(cut) = cut(messages, plan.keep) else {
        return Ok(false);
    };
    let summary = summarized(&messages[..cut], plan, ask)?;
    let mut next = vec![Message {
        role: Role::User,
        blocks: vec![Block::Reminder(format!(
            "{}\n\n{summary}",
            crate::notes::CONTINUES
        ))],
    }];
    next.extend(messages.drain(cut..));
    *messages = next;
    Ok(true)
}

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

fn cut(messages: &[Message], keep: u64) -> Option<usize> {
    let mut kept = 0;
    let mut cut = None;
    for (at, message) in messages.iter().enumerate().rev() {
        kept += estimate(std::slice::from_ref(message));
        if kept > keep && cut.is_some() {
            break;
        }
        if message.role == Role::Assistant && at > 0 {
            cut = Some(at);
        }
    }
    cut
}

fn prompt(older: &[Message], plan: &Plan) -> String {
    let mut lines: Vec<(bool, String)> = older.iter().map(rendered).collect();
    let mut size: usize = lines.iter().map(|(_, line)| line.len()).sum();
    let limit = usize::try_from(plan.budget.saturating_mul(BYTES_PER_TOKEN)).unwrap_or(usize::MAX);
    let mut omitted = 0;
    for (asked, line) in &mut lines {
        if size <= limit || plan.budget == 0 {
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
    let mut text = format!("{}\n\n{}", kept.join("\n\n"), plan.texts.summarize);
    if omitted > 0 {
        text.push_str(&format!(
            "\n\n{omitted} older messages were left out to fit the context window."
        ));
    }
    focused(&mut text, plan);
    text
}

fn instructions(plan: &Plan) -> String {
    let mut text = format!("{}\n\n{}", plan.texts.summarizer, plan.texts.summarize);
    focused(&mut text, plan);
    text
}

fn focused(text: &mut String, plan: &Plan) {
    if let Some(focus) = plan.focus.filter(|focus| !focus.trim().is_empty()) {
        text.push_str(&format!(
            "\n\nThe user asked the summary to focus on: {focus}"
        ));
    }
}

pub(crate) fn rendered(message: &Message) -> (bool, String) {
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
            Some(format!("[{label}] {}", head(content, RESULT_BYTES)))
        }
        Block::Thinking { .. } | Block::Native { .. } => None,
    }
}

pub(crate) fn head(text: &str, bytes: usize) -> String {
    if text.len() <= bytes {
        return text.to_string();
    }
    let mut end = bytes;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{} ... [{} more bytes]", &text[..end], text.len() - end)
}

fn going(plan: &Plan) -> Result<(), Refusal> {
    if (plan.cancelled)() {
        return Err(Refusal::from(CANCELLED.to_string()));
    }
    Ok(())
}

fn summarized(older: &[Message], plan: &Plan, ask: &mut Summarizer) -> Result<String, Refusal> {
    going(plan)?;
    let first = if plan.shared {
        ask(older, &instructions(plan))
    } else {
        ask(&[], &prompt(older, plan))
    };
    going(plan)?;
    let problem = match first.map(|reply| summary(&reply)) {
        Ok(Ok(summary)) => return Ok(summary),
        Ok(Err(problem)) => Some(problem),
        Err(_) if plan.shared => None,
        Err(refusal) => return Err(refusal),
    };
    let transcript = prompt(older, plan);
    let again = match problem {
        Some(problem) => format!(
            "{transcript}\n\nYour previous reply was rejected: {problem}. Write the whole summary again, complete, inside <summary></summary>."
        ),
        None => transcript,
    };
    summary(&ask(&[], &again)?).map_err(|problem| {
        Refusal::from(format!(
            "the conversation could not be compacted: {problem}; try /compact again"
        ))
    })
}

fn summary(reply: &str) -> Result<String, String> {
    let open =
        |tag: &str| reply.contains(&format!("<{tag}>")) && !reply.contains(&format!("</{tag}>"));
    if open("summary") || (open("analysis") && !reply.contains("<summary>")) {
        return Err("the summary was cut off before its closing tag".to_string());
    }
    let found = extract(reply);
    if found.is_empty() {
        return Err("the model returned an empty summary".to_string());
    }
    Ok(found)
}

fn extract(reply: &str) -> String {
    if let Some(start) = reply.find("<summary>") {
        let body = &reply[start + "<summary>".len()..];
        let end = body.find("</summary>").unwrap_or(body.len());
        return body[..end].trim().to_string();
    }
    let analysis = reply
        .find("<analysis>")
        .and_then(|start| Some((start, start + reply[start..].find("</analysis>")?)));
    match analysis {
        Some((start, end)) => format!("{}{}", &reply[..start], &reply[end + "</analysis>".len()..]),
        None => reply.to_string(),
    }
    .trim()
    .to_string()
}

#[cfg(test)]
mod tests;
