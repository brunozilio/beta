use crate::app::App;
use crate::remote::Handoff;
use sdk::{Block, Message, Role};
use sys::tr;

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
mod tests {
    use super::*;

    fn reply(text: &str) -> Message {
        Message {
            role: Role::Assistant,
            blocks: vec![Block::Text(text.to_string())],
        }
    }

    fn asked(text: &str) -> Message {
        Message {
            role: Role::User,
            blocks: vec![Block::Text(text.to_string())],
        }
    }

    fn called() -> Message {
        Message {
            role: Role::Assistant,
            blocks: vec![Block::ToolUse {
                id: "t1".into(),
                name: "bash".into(),
                input: json::Value::Null,
            }],
        }
    }

    #[test]
    fn a_turn_stopped_to_move_it_is_told_to_carry_on_before_the_lines_typed_meanwhile() {
        let typed = ["also check the docs".to_string()];
        let stopped = [asked("fix it"), called(), asked("ran")];
        assert_eq!(
            carried(&stopped, &typed),
            format!("{CARRY_ON}\n\nalso check the docs")
        );
        assert_eq!(carried(&[asked("fix it")], &[]), CARRY_ON);
        assert_eq!(carried(&[asked("fix it"), called()], &[]), CARRY_ON);
        let finished = [asked("fix it"), reply("result: fixed")];
        assert_eq!(carried(&finished, &[]), "");
        assert_eq!(carried(&finished, &typed), "also check the docs");
    }

    #[test]
    fn a_result_line_names_the_outcome_and_gives_the_headline() {
        let messages = [
            asked("fix it"),
            reply("Ran the tests: all green.\n\n**result:** The login test passes again"),
        ];
        assert_eq!(
            said(&messages),
            Said {
                text: "The login test passes again".into(),
                outcome: "completed".into()
            }
        );
    }

    #[test]
    fn needs_input_and_failed_are_read_too_and_the_last_mark_wins() {
        let messages = [reply(
            "needs input: the staging token\nFailed: no such repo",
        )];
        assert_eq!(said(&messages).outcome, "failed");
        assert_eq!(said(&messages).text, "no such repo");
        let messages = [reply("Needs input: the staging token")];
        assert_eq!(said(&messages).outcome, "needs input");
    }

    #[test]
    fn without_a_mark_the_first_line_of_the_last_reply_is_said() {
        let messages = [
            reply("old"),
            asked("go"),
            reply("\n  Looking at the logs now\nmore"),
        ];
        assert_eq!(
            said(&messages),
            Said {
                text: "Looking at the logs now".into(),
                outcome: String::new()
            }
        );
        assert_eq!(said(&[]), Said::default());
        assert_eq!(said(&[reply(&"x".repeat(500))]).text.len(), LONGEST_SAID);
    }
}
