use super::{hooks, told};
use crate::hooks::reminders::testing::{Bed, fired};
use crate::prompts::WIDENED;
use sdk::hook::{Event, Room};
use sdk::{Block, Message, Role};

fn submitted(hooks: &[Box<dyn sdk::Hook>], bed: &Bed) -> Option<String> {
    let message = Message {
        role: Role::User,
        blocks: vec![Block::Text("hi".to_string())],
    };
    let event = Event::UserPromptSubmit {
        text: "hi",
        message: &message,
        room: Room::default(),
    };
    fired(hooks, &bed.ctx(), &event, true).context
}

#[test]
fn an_added_folder_is_told_once_and_again_after_the_conversation_starts_over() {
    let (bed, hooks) = (Bed::default(), hooks());
    assert_eq!(submitted(&hooks, &bed), None);
    let added = Event::FolderAdded { folder: "/srv/api" };
    fired(&hooks, &bed.ctx(), &added, true);
    assert_eq!(submitted(&hooks, &bed), Some(format!("{WIDENED} /srv/api")));
    assert_eq!(submitted(&hooks, &bed), None);
    let start = Event::SessionStart { resumed: false };
    fired(&hooks, &bed.ctx(), &start, true);
    assert_eq!(
        submitted(&hooks, &bed),
        Some(told(&["/srv/api".to_string()]))
    );
}

#[test]
fn each_folder_is_told_on_its_own_line() {
    let folders = ["/a".to_string(), "/b".to_string()];
    assert_eq!(told(&folders), format!("{WIDENED} /a\n{WIDENED} /b"));
}
