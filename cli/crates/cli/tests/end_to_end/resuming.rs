use super::{BYPASS, World, with_app};
use ::commands::handle;
use harness::{Resumed, Spend};
use sdk::transcript::message_json;
use sdk::{Block, Message};

struct Seen {
    id: String,
    transcript: String,
    spend: Spend,
    tallies: Vec<(usize, u64)>,
}

fn transcript(messages: &[Message]) -> String {
    let line = |message: &Message| message_json(message).to_json() + "\n";
    messages.iter().map(line).collect()
}

fn seen(app: &::commands::App) -> Seen {
    let session = &app.session;
    let tallies = app.kept().tallies(session.id(), session.messages());
    Seen {
        id: session.id().to_string(),
        transcript: transcript(session.messages()),
        spend: session.spend(),
        tallies: tallies
            .iter()
            .map(|each| (each.after, each.spent.calls))
            .collect(),
    }
}

fn hears(world: &World, text: &str) -> bool {
    let tape = world.tape.lock().unwrap();
    let blocks = tape
        .iter()
        .flat_map(|turn| &turn.messages)
        .flat_map(|message| &message.blocks);
    let mut notes = blocks.filter_map(|block| match block {
        Block::Reminder(said) => Some(said),
        _ => None,
    });
    notes.any(|said| said.contains(text))
}

#[test]
fn a_conversation_opened_in_a_new_process_hears_that_its_background_command_is_gone() {
    const GONE: &str = "with the output not read yet: bg_1.";
    let before = World::default();
    let (id, messages) = with_app(&before, BYPASS, true, |app| {
        handle(app, "demo serve").unwrap();
        handle(app, "hello").unwrap();
        (
            app.session.id().to_string(),
            app.session.messages().to_vec(),
        )
    });
    assert!(!hears(&before, GONE));
    let after = World::default();
    with_app(&after, BYPASS, true, |app| {
        let resumed = Resumed {
            messages,
            ..Resumed::default()
        };
        app.session.resume(&id, resumed).unwrap();
        handle(app, "hello again").unwrap();
    });
    assert!(hears(&after, GONE));
}

#[test]
fn a_resumed_conversation_is_the_one_in_memory_after_tools_a_rewind_and_a_compaction() {
    let world = World::default();
    let before = with_app(&world, BYPASS, true, |app| {
        for input in ["demo edit", "hello", "hello again"] {
            handle(app, input).unwrap();
        }
        assert_eq!(app.session.rewind(), Ok(Some("hello again".to_string())));
        handle(app, "/compact").unwrap();
        handle(app, "demo tasks").unwrap();
        seen(app)
    });
    assert!(before.transcript.contains("summarized to save context"));
    assert!(before.transcript.contains("tool_result"));
    let after = with_app(&world, BYPASS, true, |app| {
        handle(app, &format!("/resume {}", before.id)).unwrap();
        seen(app)
    });
    assert_eq!(after.transcript, before.transcript);
    assert_eq!(after.spend, before.spend);
    assert_eq!(after.tallies, before.tallies);
    assert!(!after.tallies.is_empty());
}
