use super::super::{Screen, lock};
use super::Op;
use json::Value;
use sdk::{Block, Message, Role};
use std::sync::{Arc, Mutex};
use ui::terminal::Terminal;

fn message(role: Role, blocks: Vec<Block>) -> Message {
    Message { role, blocks }
}

fn conversation() -> Vec<Message> {
    vec![
        message(
            Role::User,
            vec![
                Block::Text("fix the login page".to_string()),
                Block::Reminder("Today is 2026-12-10.".to_string()),
            ],
        ),
        message(
            Role::Assistant,
            vec![
                Block::Text("Reading the routes.".to_string()),
                Block::ToolUse {
                    id: "call-1".to_string(),
                    name: "Read".to_string(),
                    input: Value::Null,
                },
            ],
        ),
        message(
            Role::User,
            vec![Block::ToolResult {
                id: "call-1".to_string(),
                content: "fn login() {}".to_string(),
                is_error: false,
                images: None,
            }],
        ),
        message(
            Role::Assistant,
            vec![Block::Text("Done: the form posts again.".to_string())],
        ),
    ]
}

fn played(messages: &[Message]) -> Vec<Op> {
    tallied(messages, &[])
}

fn tallied(messages: &[Message], tallies: &[(usize, String)]) -> Vec<Op> {
    let terminal = Terminal::new(Vec::new(), Vec::new(), false);
    let screen = Screen::new(Arc::new(Mutex::new(terminal)));
    screen.echo("an earlier conversation").unwrap();
    screen.replay(messages, tallies).unwrap();
    lock(&screen.mirrors.stage).ops.clone()
}

#[test]
fn a_resumed_conversation_replaces_the_screen_with_its_own_messages() {
    let ops = played(&conversation());
    assert!(!ops.contains(&Op::Echo("an earlier conversation".to_string())));
    assert!(ops.contains(&Op::Echo("fix the login page".to_string())));
    assert!(ops.contains(&Op::Stream("Reading the routes.".to_string(), false)));
    assert!(ops.contains(&Op::Stream(
        "Done: the form posts again.".to_string(),
        false
    )));
    assert_eq!(ops.last(), Some(&Op::EndTurn));
}

#[test]
fn a_tool_result_is_shown_under_the_call_it_answers() {
    let ops = played(&conversation());
    let call = ops
        .iter()
        .position(|op| matches!(op, Op::Call { name, .. } if name == "Read"));
    let result = ops.iter().position(|op| {
        matches!(op, Op::Result { name, ok: true, text, .. } if name == "Read" && text == "fn login() {}")
    });
    assert!(call.is_some() && result > call);
}

#[test]
fn what_the_harness_added_to_a_message_is_never_echoed_as_the_persons_words() {
    let ops = played(&conversation());
    let echoed: Vec<&Op> = ops.iter().filter(|op| matches!(op, Op::Echo(_))).collect();
    assert_eq!(echoed, [&Op::Echo("fix the login page".to_string())]);
}

#[test]
fn each_turn_ends_with_its_usage_line_again_after_its_last_message() {
    let line = "  3.2s · 1.2k in · 640 out".to_string();
    let ops = tallied(&conversation(), &[(3, line.clone())]);
    let answer = ops
        .iter()
        .position(|op| *op == Op::Stream("Done: the form posts again.".to_string(), false));
    let printed = ops.iter().position(|op| *op == Op::Print(line.clone()));
    assert!(answer.is_some() && printed > answer);
    assert_eq!(
        ops.iter().filter(|op| matches!(op, Op::Print(_))).count(),
        1
    );
}
