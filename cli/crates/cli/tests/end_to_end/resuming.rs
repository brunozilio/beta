use super::{BYPASS, World, with_app};
use ::commands::handle;
use harness::Spend;
use sdk::Message;
use sdk::transcript::message_json;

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
