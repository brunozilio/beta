use super::message;
use crate::threads::model::{Comment, Thread, Who};

fn said(name: &str, text: &str) -> Comment {
    Comment {
        id: "c".into(),
        by: Who {
            id: name.into(),
            name: name.into(),
        },
        from: String::new(),
        text: text.into(),
        at: 0,
        edited: None,
        reactions: Vec::new(),
    }
}

fn thread(side: &str, outdated: bool, comments: Vec<Comment>) -> Thread {
    Thread {
        id: "t".into(),
        path: "api/a.ts".into(),
        side: side.into(),
        line: 7,
        code: "  let x = 1;".into(),
        outdated,
        comments,
        resolved: None,
        reopened: None,
        rev: 1,
        sent: 0,
        sent_at: None,
    }
}

#[test]
fn the_message_quotes_each_thread_s_place_code_and_whole_conversation() {
    let first = thread(
        "new",
        false,
        vec![
            said("Ana", "Off by default"),
            said("Ivo", "Agreed\nand tested"),
        ],
    );
    let second = thread("old", true, vec![said("Ivo", "Keep this")]);
    let text = message(&[&first, &second], false);
    assert!(text.starts_with("Review notes on your changes."));
    assert!(text.contains("1. api/a.ts, line 7:\n   > let x = 1;\n   Ana: Off by default\n   Ivo: Agreed\n   and tested"), "{text}");
    assert!(
        text.contains("2. api/a.ts, removed line 7 (the code there has changed since):"),
        "{text}"
    );
}

#[test]
fn requesting_changes_says_so_first() {
    let one = thread("new", false, vec![said("Ana", "Fix")]);
    assert!(message(&[&one], true).starts_with("Changes are requested"));
}

#[test]
fn each_note_carries_the_mark_its_answer_names_and_the_agent_s_own_words_read_as_its_own() {
    let mut answered = said("server", "Left as it was");
    answered.from = "agent".into();
    let one = thread("new", false, vec![said("Ana", "Fix"), answered]);
    let text = message(&[&one], false);
    assert!(
        text.contains("   You answered: Left as it was\n   Its mark: note-t"),
        "{text}"
    );
    assert!(text.ends_with("the person reads it under that note."));
}
