use super::Background;
use crate::hooks::reminders::testing::{Bed, Still, fired_in, past};
use sdk::hook::{Event, Hook, Room};
use sdk::ports::Shell;
use sdk::{Block, Message, Role};

fn user(block: Block) -> Message {
    Message {
        role: Role::User,
        blocks: vec![block],
    }
}

fn result(content: &str) -> Message {
    user(Block::ToolResult {
        id: "call".to_string(),
        content: content.to_string(),
        is_error: false,
        images: None,
    })
}

fn holding(messages: Vec<Message>) -> Still {
    Still {
        messages,
        ..Still::default()
    }
}

fn opens(hooks: &[Box<dyn Hook>], bed: &Bed, still: &Still, resumed: bool) {
    let event = Event::SessionStart { resumed };
    fired_in(hooks, &bed.ctx(), &event, (true, still));
}

fn hears(hooks: &[Box<dyn Hook>], bed: &Bed, still: &Still) -> Option<String> {
    let message = user(Block::Text("go on".to_string()));
    let event = Event::UserPromptSubmit {
        text: "go on",
        message: &message,
        room: Room::default(),
    };
    fired_in(hooks, &bed.ctx(), &event, (true, still)).context
}

#[test]
fn a_resumed_conversation_is_told_once_which_of_its_commands_are_gone() {
    let bed = Bed::default();
    let still = holding(vec![
        result("Started bg_6 in the background. Read its output with TaskOutput."),
        result("Monitoring bg_7. Its new lines will reach you as notes."),
        user(Block::Text("Summary: the build runs as bg_2.".to_string())),
    ]);
    let hooks = Background::default().reminded().hooks;
    opens(&hooks, &bed, &still, true);
    let said = hears(&hooks, &bed, &still).unwrap();
    assert!(said.contains("bg_2, bg_6, bg_7"), "{said}");
    assert!(bed.screen.notes().is_empty());
    assert_eq!(hears(&hooks, &bed, &still), None);
}

#[test]
fn a_resumed_conversation_is_not_told_of_what_it_still_has_or_never_started() {
    let bed = Bed::default();
    bed.disk.start("npm start", "/work").unwrap();
    let hooks = Background::default().reminded().hooks;
    let kept = holding(vec![
        result("Started bg_1 in the background."),
        result("a file that names bg_9 and .bg_dark"),
        user(Block::Text("the class bg_dark".to_string())),
    ]);
    opens(&hooks, &bed, &kept, true);
    assert_eq!(hears(&hooks, &bed, &kept), None);
    let gone = holding(vec![result("Started bg_6 in the background.")]);
    opens(&hooks, &bed, &gone, false);
    assert_eq!(hears(&hooks, &bed, &gone), None);
}

#[test]
fn a_command_that_ended_by_itself_is_told_once_and_shown_as_a_note() {
    let bed = Bed::default();
    let (ctx, step) = (bed.ctx(), past("Bash", "{}", true));
    let background = Background::default();
    let id = bed.disk.start("npm test -- --watch", "/work").unwrap();
    assert_eq!(background.message(&ctx, true), None);
    bed.disk.end(&id, 1);
    let notice = "Background command bg_1 (npm test -- --watch) exited with status 1. Read its output with TaskOutput if needed.";
    assert_eq!(background.after(&ctx, &step, false), None);
    assert_eq!(background.after(&ctx, &step, true).as_deref(), Some(notice));
    assert_eq!(background.message(&ctx, false), None);
    assert_eq!(bed.screen.notes(), vec![notice.to_string()]);
}

#[test]
fn a_command_that_was_stopped_is_not_told() {
    let bed = Bed::default();
    let id = bed.disk.start("npm start", "/work").unwrap();
    bed.disk.stop(&id).unwrap();
    assert_eq!(Background::default().message(&bed.ctx(), false), None);
}

#[test]
fn a_local_address_without_a_running_command_is_sent_back_once_per_message() {
    let bed = Bed::default();
    let ctx = bed.ctx();
    let background = Background::default();
    let reply = "The app is up at http://localhost:3000";
    assert!(
        background
            .stopping(&ctx, reply)
            .unwrap()
            .contains("run_in_background: true")
    );
    assert_eq!(background.stopping(&ctx, reply), None);
    background.message(&ctx, false);
    let id = bed.disk.start("npm start", "/work").unwrap();
    assert_eq!(background.stopping(&ctx, reply), None);
    assert_eq!(background.stopping(&ctx, "The tests pass."), None);
    bed.disk.end(&id, 0);
    assert!(background.stopping(&ctx, "Open 127.0.0.1:8080").is_some());
}

#[test]
fn an_address_only_inside_a_code_block_is_an_instruction_and_not_sent_back() {
    let bed = Bed::default();
    let reply = "Run it:\n```bash\nnpm start  # http://localhost:3000\ncurl localhost:3000/health\n```\nThe tests pass.";
    assert_eq!(Background::default().stopping(&bed.ctx(), reply), None);
}

#[test]
fn an_address_in_prose_after_a_code_block_is_still_sent_back() {
    let bed = Bed::default();
    let reply = "```bash\nnpm start\n```\nIt is up at http://localhost:3000";
    assert!(Background::default().stopping(&bed.ctx(), reply).is_some());
}

#[test]
fn the_reminder_asks_to_explain_how_to_start_unless_the_person_wants_it_running() {
    let bed = Bed::default();
    let said = Background::default()
        .stopping(&bed.ctx(), "Open http://localhost:3000")
        .unwrap();
    assert!(said.contains("Unless the person asked for it to keep running, do not start it"));
    assert!(said.contains("leave the project's defaults as they are"));
}
