use super::{World, field, ready, summary};
use crate::context::{parse, render};
use sdk::ports::{Files, Store};
use sdk::{Block, Message, Role};
use testkit::PROMPTS;

fn on(world: &World) {
    world.shelf.configure(r#"{"context_editing":true}"#);
}

fn file(id: &str) -> String {
    format!("/home/sessions/{id}.context.json")
}

fn said(text: &str) -> Message {
    Message {
        role: Role::User,
        blocks: vec![Block::Text(text.to_string())],
    }
}

fn reminded(message: &Message, text: &str) -> bool {
    let has = |block: &Block| matches!(block, Block::Reminder(said) if said.contains(text));
    message.blocks.iter().any(has)
}

fn records(world: &World, id: &str, kind: &str) -> usize {
    let lines = world.shelf.spending(id);
    let named =
        |line: &&json::Value| line.get("record").and_then(json::Value::as_str) == Some(kind);
    lines.iter().filter(named).count()
}

fn answered(input: u64) -> String {
    format!("{{\"text\":\"done\"}}\n{{\"output\":1,\"input\":{input}}}\n{{\"done\":true}}\n")
}

#[test]
fn the_context_file_is_written_after_each_step_and_named_on_the_first_message_only_when_on() {
    let world = World::default();
    let host = world.host();
    let mut session = ready(&host);
    world.done();
    session.send("first", None).unwrap();
    assert!(!world.disk.exists(&file(session.id())));
    assert_eq!(session.context_edits(), None);
    on(&world);
    let mut session = ready(&host);
    world.done();
    session.send("first", None).unwrap();
    let written = world.disk.read(&file(session.id())).unwrap();
    assert_eq!(parse(&written).unwrap(), session.messages());
    let system = field(&world.bench.requests()[1], "system");
    assert!(system.contains("context file text") && !system.contains(session.id()));
    let pointer = format!("context path text {}", file(session.id()));
    assert!(reminded(&session.messages()[0], &pointer));
    assert_eq!(session.context_edits(), Some(0));
}

#[test]
fn an_edit_between_messages_is_what_the_next_call_sends_and_the_record_keeps_everything() {
    let world = World::default();
    on(&world);
    let host = world.host();
    let mut session = ready(&host);
    world.done();
    session.send("first", None).unwrap();
    let id = session.id().to_string();
    world
        .disk
        .write(&file(&id), &render(&[said("short first")]))
        .unwrap();
    world.done();
    session.send("second", None).unwrap();
    let messages = session.messages();
    assert_eq!(messages.len(), 2);
    assert_eq!(
        messages[0].blocks[0],
        Block::Text("short first".to_string())
    );
    assert!(reminded(&messages[0], "context loaded text 3 -> 1"));
    assert!(field(&world.bench.requests()[1], "messages") == "1");
    assert_eq!(session.context_edits(), Some(1));
    assert_eq!(session.transcript().len(), 4);
    assert_eq!(records(&world, &id, "context_edit"), 1);
    assert_eq!(session.spend().count(), 2);
    assert!(
        world
            .disk
            .exists(&format!("/home/sessions/{id}.context.good.json"))
    );
    let notes = world.screen.notes();
    assert!(notes.iter().any(|note| note.contains("3 -> 1 messages")));
}

#[test]
fn a_broken_edit_is_refused_with_a_note_and_the_file_holds_the_context_again() {
    let world = World::default();
    on(&world);
    let host = world.host();
    let mut session = ready(&host);
    world.done();
    session.send("first", None).unwrap();
    let id = session.id().to_string();
    world.disk.write(&file(&id), "{broken").unwrap();
    world.done();
    session.send("second", None).unwrap();
    let messages = session.messages();
    assert_eq!(messages.len(), 4);
    assert!(reminded(
        &messages[2],
        "context invalid text the file is not valid JSON"
    ));
    let again = parse(&world.disk.read(&file(&id)).unwrap()).unwrap();
    assert_eq!(again, messages);
    assert_eq!(session.context_edits(), Some(0));
}

#[test]
fn a_provider_refusing_an_edited_context_gets_the_one_before_and_the_turn_carries_on() {
    let world = World::default();
    on(&world);
    let host = world.host();
    let mut session = ready(&host);
    world.done();
    session.send("first", None).unwrap();
    let id = session.id().to_string();
    world
        .disk
        .write(&file(&id), &render(&[said("short first")]))
        .unwrap();
    world.bench.answer(400, &["bad request"]);
    world.done();
    assert_eq!(session.send("second", None).unwrap().text, "done");
    let messages = session.messages();
    assert_eq!(messages.len(), 4);
    assert_eq!(messages[0].blocks[0], Block::Text("first".to_string()));
    assert!(reminded(&messages[2], "context refused text"));
    assert!(!reminded(&messages[2], "context loaded text"));
    assert_eq!(records(&world, &id, "context_edit"), 2);
    assert!(
        !world
            .disk
            .exists(&format!("/home/sessions/{id}.context.good.json"))
    );
}

#[test]
fn with_context_editing_on_only_a_window_about_to_overflow_is_compacted_and_nothing_is_masked() {
    let world = World::default();
    on(&world);
    let host = world.host();
    let mut session = ready(&host);
    world.bench.answer(200, &[&answered(920)]);
    session.send("first", None).unwrap();
    world.bench.answer(200, &[&answered(960)]);
    session.send("second", None).unwrap();
    assert_eq!(world.bench.requests().len(), 2);
    assert!(
        !world
            .screen
            .notes()
            .iter()
            .any(|note| note == PROMPTS.masked)
    );
    summary(&world);
    world.done();
    session.send("third", None).unwrap();
    assert_eq!(world.bench.requests().len(), 4);
    assert!(
        world
            .screen
            .notes()
            .iter()
            .any(|note| note.contains(PROMPTS.full))
    );
    assert_eq!(session.transcript().len(), 6);
    let mirrored = parse(&world.disk.read(&file(session.id())).unwrap()).unwrap();
    assert_eq!(mirrored, session.messages());
}
