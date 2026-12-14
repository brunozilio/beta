use super::*;
use crate::store::tests::{Fired, store};
use sdk::ports::Files;
use testkit::{Memory, said};

#[test]
fn the_first_append_of_a_session_mends_a_torn_file_so_it_stays_resumable() {
    let files = Memory::default();
    let asked = r#"{"role":"user","blocks":[{"type":"text","text":"hi"}]}"#;
    let torn = format!("{asked}\n{{\"role\":\"assi");
    files.write("/home/sessions/0001-a.jsonl", &torn).unwrap();
    assert_eq!(store(&files).load("0001-a").unwrap().len(), 1);
    let hooks = saving("/home");
    let fired = Fired::new(&files, "0001-a", "/work");
    for text in ["second", "third"] {
        let messages = [said(text)];
        let event = Event::MessagesAppended {
            messages: &messages,
        };
        let answer = fired.run(hooks[0].as_ref(), &event);
        assert_eq!(answer.block, None);
    }
    assert_eq!(store(&files).load("0001-a").unwrap().len(), 3);
    let text = files.read("/home/sessions/0001-a.jsonl").unwrap();
    assert!(!text.contains("assi"), "{text}");
}

#[test]
fn a_rewritten_conversation_replaces_the_file() {
    let files = Memory::default();
    let hooks = saving("/home");
    let fired = Fired::new(&files, "0001-a", "/work");
    let first = [said("one"), said("two")];
    fired.run(
        hooks[0].as_ref(),
        &Event::MessagesAppended { messages: &first },
    );
    let kept = [said("summary")];
    fired.run(
        hooks[1].as_ref(),
        &Event::ConversationRewritten {
            messages: &kept,
            by: "compact",
        },
    );
    assert_eq!(store(&files).load("0001-a").unwrap(), kept.to_vec());
}

#[test]
fn a_conversation_another_session_took_is_not_saved_and_the_person_is_told_why() {
    let files = Memory::default();
    let hooks = saving("/home");
    let fired = Fired::new(&files, "0001-a", "/work");
    let first = [said("one")];
    fired.run(
        hooks[0].as_ref(),
        &Event::MessagesAppended { messages: &first },
    );
    files
        .write("/home/sessions/0001-a.owner", "another-session")
        .unwrap();
    let late = [said("late")];
    let appended = fired.run(
        hooks[0].as_ref(),
        &Event::MessagesAppended { messages: &late },
    );
    let rewritten = fired.run(
        hooks[1].as_ref(),
        &Event::ConversationRewritten {
            messages: &late,
            by: "compact",
        },
    );
    for answer in [appended, rewritten] {
        let told = answer.block.unwrap();
        assert!(
            told.starts_with("the conversation could not be saved"),
            "{told}"
        );
        assert!(told.contains("/resume 0001-a"), "{told}");
    }
    assert_eq!(store(&files).load("0001-a").unwrap(), first.to_vec());
}
