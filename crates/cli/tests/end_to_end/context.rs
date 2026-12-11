use super::{BYPASS, World, with_app};
use ::commands::handle;
use sdk::ports::Files;
use sdk::{Block, Message, Turn};

const READ: &str = "1999\t1999";
const SUMMARY: &str = "Summary: big.txt counts from 1 to 20000.";

fn big(world: &World) {
    let lines: Vec<String> = (1..=20_000).map(|n| n.to_string()).collect();
    world
        .disk
        .write("/work/big.txt", &lines.join("\n"))
        .unwrap();
}

fn trimmed(world: &World, mode: usize) -> String {
    big(world);
    with_app(world, mode, true, |app| {
        handle(app, "trim big.txt").unwrap();
        app.session.id().to_string()
    })
}

fn main_turns(world: &World) -> Vec<Turn> {
    let tape = world.tape.lock().unwrap();
    tape.iter()
        .filter(|turn| !turn.tools.is_empty())
        .cloned()
        .collect()
}

fn turns_first(turn: &Turn) -> Vec<Message> {
    turn.messages.iter().take(1).cloned().collect()
}

fn holds(messages: &[Message], text: &str) -> bool {
    let has = |block: &Block| match block {
        Block::Text(said) | Block::Reminder(said) => said.contains(text),
        Block::ToolResult { content, .. } => content.contains(text),
        _ => false,
    };
    messages.iter().flat_map(|message| &message.blocks).any(has)
}

#[test]
fn a_step_that_edits_the_context_file_changes_what_the_next_request_carries() {
    let world = World::default();
    world
        .disk
        .write("/home/config.json", r#"{"context_editing":true}"#)
        .unwrap();
    let id = trimmed(&world, 0);
    let turns = main_turns(&world);
    assert_eq!(turns.len(), 3);
    let file = format!("/home/sessions/{id}.context.json");
    assert!(!turns[0].system.contains(&id));
    let pointer = sys::brand::fill("[{name}] your context file is ") + &file;
    assert!(turns.iter().all(|turn| holds(&turns_first(turn), &pointer)));
    assert!(holds(&turns[1].messages, READ));
    let edited = &turns[2].messages;
    assert_eq!(edited.len(), 3);
    assert_eq!(edited[0].blocks[0], Block::Text(SUMMARY.to_string()));
    assert!(!holds(edited, READ));
    let note = sys::brand::fill("[{name}] loaded your edited context (5 -> 3 messages)");
    assert!(holds(&edited[2..], &note));
    let log = world
        .disk
        .read(&format!("/home/sessions/{id}.jsonl"))
        .unwrap();
    assert!(log.contains("1999\\t1999") && log.contains("trim big.txt"));
    let usage = world
        .disk
        .read(&format!("/home/sessions/{id}.usage"))
        .unwrap();
    let record = usage.lines().find(|line| line.contains("context_edit"));
    assert!(record.is_some_and(|line| line.contains(r#""messages_after":3"#)));
    let context = world.disk.read(&file).unwrap();
    assert!(context.contains(SUMMARY) && context.contains("Done."));
    assert!(
        world
            .disk
            .exists(&format!("/home/sessions/{id}.context.good.json"))
    );
    let resumed = with_app(&world, 0, true, |app| {
        handle(app, &format!("/resume {id}")).unwrap();
        (app.session.messages().len(), app.session.transcript().len())
    });
    assert_eq!(resumed, (4, 6));
}

#[test]
fn with_context_editing_off_nothing_is_written_and_the_file_stays_outside_the_workspace() {
    let world = World::default();
    let id = trimmed(&world, BYPASS);
    let turns = main_turns(&world);
    let file = format!("/home/sessions/{id}.context.json");
    assert!(!turns[0].system.contains(&file));
    assert!(!world.disk.exists(&file));
    let last = &turns.last().unwrap().messages;
    assert!(holds(last, READ));
    assert!(holds(last, "outside the workspace"));
}
