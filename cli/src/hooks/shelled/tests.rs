use super::Shelled;
use crate::hooks::reminders::testing::{Bed, fired};
use crate::prompts::SHELL_RAN;
use sdk::hook::{Event, Room};
use sdk::{Block, Message, Role};

fn submitted(hooks: &[Box<dyn sdk::Hook>], bed: &Bed) -> Option<String> {
    let message = Message {
        role: Role::User,
        blocks: vec![Block::Text("why?".to_string())],
    };
    let event = Event::UserPromptSubmit {
        text: "why?",
        message: &message,
        room: Room::default(),
    };
    fired(hooks, &bed.ctx(), &event, true).context
}

#[test]
fn the_next_message_carries_what_the_person_ran_and_only_once() {
    let (bed, shelled) = (Bed::default(), Shelled::default());
    let hooks = shelled.hooks();
    shelled.record("make test", "boom\n(exit 3)");
    assert_eq!(shelled.last().as_deref(), Some("make test"));
    assert_eq!(shelled.untold().len(), 1);
    assert_eq!(
        submitted(&hooks, &bed),
        Some(format!(
            "{SHELL_RAN}\n<bash-input>make test</bash-input>\n<bash-output>boom\n(exit 3)</bash-output>"
        ))
    );
    assert_eq!(submitted(&hooks, &bed), None);
    assert!(shelled.untold().is_empty());
}

#[test]
fn a_new_conversation_forgets_the_commands_but_a_resumed_one_keeps_them() {
    let (bed, shelled) = (Bed::default(), Shelled::default());
    let hooks = shelled.hooks();
    shelled.record("true", "");
    fired(
        &hooks,
        &bed.ctx(),
        &Event::SessionStart { resumed: true },
        true,
    );
    assert_eq!(shelled.last().as_deref(), Some("true"));
    fired(
        &hooks,
        &bed.ctx(),
        &Event::SessionStart { resumed: false },
        true,
    );
    assert_eq!(shelled.last(), None);
    assert_eq!(submitted(&hooks, &bed), None);
}
