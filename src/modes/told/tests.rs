use super::{NOTE, told};
use crate::hooks::reminders::testing::{Bed, fired, past};
use crate::modes::Current;
use sdk::hook::Event;
use sdk::{Block, Message, Role};

fn said(hooks: &[Box<dyn sdk::Hook>], bed: &Bed) -> Option<String> {
    let message = Message {
        role: Role::User,
        blocks: vec![Block::Text("go".to_string())],
    };
    let event = Event::UserPromptSubmit {
        text: "go",
        message: &message,
        room: sdk::hook::Room::default(),
    };
    fired(hooks, &bed.ctx(), &event, true).context
}

#[test]
fn a_change_of_mode_is_told_once_and_the_default_never_at_the_start() {
    let bed = Bed::default();
    let current = Current::default();
    let hooks = told(&current);
    assert_eq!(said(&hooks, &bed), None);
    current.set(2);
    let note = said(&hooks, &bed).unwrap();
    assert!(note.starts_with(&format!("{NOTE} plan.\n\nYou are in plan mode.")));
    assert_eq!(said(&hooks, &bed), None);
    current.set(3);
    let done = past("Read", "{}", true);
    let after = Event::PostToolUse {
        past: &done,
        text: "",
    };
    let moved = fired(&hooks, &bed.ctx(), &after, true).context;
    assert_eq!(moved, Some(format!("{NOTE} bypass.")));
    assert_eq!(fired(&hooks, &bed.ctx(), &after, false).context, None);
    assert_eq!(said(&hooks, &bed), None);
}

#[test]
fn a_resumed_conversation_is_told_its_mode_once_even_the_default() {
    let bed = Bed::default();
    let current = Current::default();
    let hooks = told(&current);
    let resumed = Event::SessionStart { resumed: true };
    fired(&hooks, &bed.ctx(), &resumed, true);
    assert_eq!(said(&hooks, &bed), Some(format!("{NOTE} default.")));
    assert_eq!(said(&hooks, &bed), None);
}

#[test]
fn a_new_conversation_forgets_what_was_always_allowed() {
    let bed = Bed::default();
    let current = Current::default();
    let hooks = told(&current);
    let args = json::parse(r#"{"command":"git status"}"#).unwrap();
    let attempt = sdk::Attempt {
        tool: "Bash",
        args: &args,
        read_only: false,
        edits: false,
        paths: &[],
        root: "/work",
        files: &bed.disk,
        skill: None,
    };
    current.always().asked(&attempt);
    current.always().remember("Bash");
    assert!(current.always().holds(&attempt));
    fired(
        &hooks,
        &bed.ctx(),
        &Event::SessionStart { resumed: false },
        true,
    );
    assert!(!current.always().holds(&attempt));
}
