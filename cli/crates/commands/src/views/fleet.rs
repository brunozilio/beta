use crate::app::App;
use crate::remote::Handoff;
use sdk::{Block, Message, Role};
use words::tr;

const LONGEST_SAID: usize = 200;
const MARKS: [(&str, &str); 3] = [
    ("result:", "completed"),
    ("needs input:", "needs input"),
    ("failed:", "failed"),
];
const CARRY_ON: &str = "This conversation was moved to the background while you were working. Carry on where you stopped.";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Said {
    pub text: String,
    pub outcome: String,
}

fn marked(line: &str) -> Option<Said> {
    let plain = line.trim().trim_matches(['*', '`', '_']).trim();
    MARKS.iter().find_map(|(mark, outcome)| {
        let head = plain.get(..mark.len())?;
        if !head.eq_ignore_ascii_case(mark) {
            return None;
        }
        let text = plain[mark.len()..].trim_matches(['*', '`', '_', ' ']);
        Some(Said {
            text: text.to_string(),
            outcome: (*outcome).to_string(),
        })
    })
}

fn short(text: &str) -> String {
    text.chars().take(LONGEST_SAID).collect()
}

pub fn said(messages: &[Message]) -> Said {
    let reply = messages
        .iter()
        .rev()
        .find(|each| each.role == Role::Assistant);
    let texts = reply.into_iter().flat_map(|reply| &reply.blocks);
    let text: Vec<&str> = texts
        .filter_map(|block| match block {
            Block::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    let text = text.join("\n");
    let found = text.lines().rev().find_map(marked);
    let said = found.unwrap_or_else(|| Said {
        text: text
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or_default()
            .to_string(),
        outcome: String::new(),
    });
    Said {
        text: short(&said.text),
        outcome: said.outcome,
    }
}

fn away(app: &mut App, task: &str) -> Result<String, String> {
    let moving = !app.session.messages().is_empty();
    let id = app.session.id().to_string();
    let handoff = Handoff {
        workspace: &app.host.root,
        resume: if moving { &id } else { "" },
        prompt: task,
    };
    app.remote.background(&handoff)?;
    if !moving {
        return Ok(String::new());
    }
    app.session.clear();
    app.console.clear()?;
    app.menus(&[]);
    Ok(id)
}

pub fn background(app: &mut App, task: &str) -> Result<(), String> {
    let task = task.trim();
    if app.session.messages().is_empty() && task.is_empty() {
        return Err(tr!(
            "There is nothing to move to the background yet; type /background followed by a task to start one there."
        )
        .to_string());
    }
    if app.remote.headless() {
        app.remote.retreat()?;
        return match task.is_empty() {
            true => Ok(()),
            false => crate::handle(app, task),
        };
    }
    let moved = away(app, task)?;
    app.remote.fleet(crate::views::remote::status(app), &moved)
}

fn stopped(messages: &[Message]) -> bool {
    messages.last().is_some_and(|last| {
        last.role == Role::User
            || last
                .blocks
                .iter()
                .any(|block| matches!(block, Block::ToolUse { .. }))
    })
}

fn carried(messages: &[Message], queued: &[String]) -> String {
    let stopped = stopped(messages).then_some(CARRY_ON.to_string());
    let parts: Vec<String> = stopped.into_iter().chain(queued.iter().cloned()).collect();
    parts.join("\n\n")
}

pub fn sessions(app: &mut App, queued: &[String]) -> Result<(), String> {
    let moved = if app.session.messages().is_empty() {
        String::new()
    } else {
        let task = carried(app.session.messages(), queued);
        away(app, &task)?
    };
    app.remote.fleet(crate::views::remote::status(app), &moved)
}

#[cfg(test)]
mod tests;
