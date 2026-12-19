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
            name: "Bash".into(),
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
