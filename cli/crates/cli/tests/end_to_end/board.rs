use super::{NOTES, Unplugged, World, host_on, mock, plugged, scripted};
use ::commands::App;
use cli::app::Hub;
use cli::embed::Alone;
use cli::print::{Asked, Format, Inbox, Printer, serve};
use harness::Session;
use json::Value;
use sdk::ports::Files;
use std::time::Duration;

fn asked(prompt: &str, mode: &str) -> Asked {
    Asked {
        prompt: prompt.to_string(),
        model: Some(mock::MODEL.to_string()),
        effort: None,
        mode: mode.to_string(),
        format: Format::Jsonl,
        settings: Vec::new(),
        trusting: false,
        agent: None,
        input: Format::Jsonl,
        resume: None,
        by: None,
    }
}

fn boarded(world: &World, asked: &Asked, lines: &[&str]) -> Vec<Value> {
    let inbox = Inbox::default();
    lines.iter().for_each(|line| inbox.take(line));
    inbox.close();
    let printer = Printer::new(world.sink.clone(), Format::Jsonl).talking(inbox);
    let http = mock::Offline {
        real: &world.bench,
        pace: Duration::ZERO,
    };
    let store = builtin::store::JsonFiles {
        files: &world.disk,
        home: "/home".to_string(),
    };
    let vault = builtin::store::JsonVault {
        files: &world.disk,
        home: "/home".to_string(),
    };
    let config = builtin::store::Store::config(&store).unwrap();
    let host = host_on(world, (&printer, &http, &vault), (config, None));
    let services = builtin::tools::connector::Shared::default();
    let current = builtin::modes::Current::default();
    let (mut parts, languages, commands, (signins, shelled)) =
        scripted(world, &services, &host, &current);
    parts
        .hooks
        .push(builtin::store::configured(&host.home, Vec::new()));
    let mut session = Session::open(parts, &host.core).unwrap();
    let key = [("key".to_string(), "test".to_string())];
    ::commands::signing::connect((&mut session, &signins, &host, &Unplugged), mock::ID, &key)
        .unwrap();
    let started = (
        session,
        signins,
        shelled,
        services,
        languages,
        plugged(),
        commands,
        current,
    );
    let alone = Alone("no phone here");
    let ports = (&Hub as _, &alone as _, &Unplugged as _);
    let mut app = App::new(&printer, &host, ports, started, true);
    serve(&mut app, &printer, asked).unwrap();
    world
        .sink
        .text()
        .lines()
        .map(|line| json::parse(line).unwrap())
        .collect()
}

fn field<'a>(event: &'a Value, key: &str) -> &'a str {
    event.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn kinds(events: &[Value]) -> Vec<&str> {
    events.iter().map(|event| field(event, "type")).collect()
}

#[test]
fn the_menus_come_first_and_an_empty_prompt_runs_nothing() {
    let world = World::default();
    let events = boarded(&world, &asked("", "default"), &[]);
    assert_eq!(
        kinds(&events),
        ["menu", "mentions", "model", "menu", "mentions"]
    );
    assert_eq!(field(&events[2], "model"), mock::MODEL);
    let arguments = events[3].get("arguments").unwrap();
    let models = arguments.get("model").and_then(Value::as_array).unwrap();
    assert!(models.iter().any(|each| field(each, "name") == mock::MODEL));
    let entries = events[0].get("entries").and_then(Value::as_array).unwrap();
    let names: Vec<&str> = entries.iter().map(|each| field(each, "name")).collect();
    assert!(
        names.contains(&"usage") && names.contains(&"commit"),
        "{names:?}"
    );
    assert!(world.tape.lock().unwrap().is_empty());
}

#[test]
fn a_command_opens_its_view_as_a_dialog_and_ends_with_done_and_no_result() {
    let world = World::default();
    let closed = r#"{"type":"console","id":1,"closed":true}"#;
    let events = boarded(&world, &asked("/usage", "default"), &[closed]);
    assert_eq!(
        kinds(&events),
        [
            "menu", "mentions", "model", "busy", "dialog", "busy", "done"
        ]
    );
    assert_eq!(field(&events[4], "kind"), "tabs");
    assert_eq!(
        events[6].to_json(),
        r#"{"type":"done","line":"/usage","ok":true}"#
    );
    assert!(world.tape.lock().unwrap().is_empty());
}

#[test]
fn a_skill_line_runs_a_turn_that_ends_with_its_result_before_done() {
    let world = World::default();
    let message = r#"{"type":"message","text":"/commit"}"#;
    let events = boarded(&world, &asked("", "default"), &[message]);
    let kinds = kinds(&events);
    let result = kinds.iter().position(|kind| *kind == "result").unwrap();
    let done = kinds.iter().position(|kind| *kind == "done").unwrap();
    assert!(result < done, "{kinds:?}");
    assert_eq!(field(&events[done], "line"), "/commit");
    assert!(!field(&events[result], "session").is_empty());
    let tape = world.tape.lock().unwrap();
    let reminded = tape[0].messages.iter().flat_map(|message| &message.blocks);
    let mut reminders = reminded.filter_map(|block| match block {
        sdk::Block::Reminder(said) => Some(said.as_str()),
        _ => None,
    });
    assert!(reminders.any(|said| said.contains("Conventional Commit")));
}

#[test]
fn a_plain_message_is_a_turn_with_its_approvals_and_a_result_after_each_turn() {
    let world = World::default();
    let events = boarded(
        &world,
        &asked("demo edit", "default"),
        &[
            r#"{"type":"permission","id":1,"allow":true}"#,
            r#"{"type":"permission","id":2,"allow":true}"#,
            r#"{"type":"message","text":"/nope"}"#,
            r#"{"type":"console","id":3,"value":0}"#,
            r#"{"type":"message","text":"demo edit","mode":"wild"}"#,
        ],
    );
    let kinds = kinds(&events);
    assert_eq!(
        kinds.iter().filter(|kind| **kind == "permission").count(),
        2
    );
    assert!(world.disk.exists(NOTES));
    let dones: Vec<&Value> = events
        .iter()
        .filter(|event| field(event, "type") == "done")
        .collect();
    assert_eq!(dones.len(), 3);
    assert_eq!(field(dones[0], "line"), "demo edit");
    let result = kinds.iter().position(|kind| *kind == "result").unwrap();
    assert!(result < kinds.iter().position(|kind| *kind == "done").unwrap());
    let failed = events.iter().find(|event| field(event, "kind") == "choose");
    assert_eq!(field(failed.unwrap(), "title"), "/nope");
    assert_eq!(dones[2].get("ok"), Some(&Value::Bool(false)));
    assert!(field(dones[2], "error").contains("no permission mode named wild"));
    assert_eq!(kinds.iter().filter(|kind| **kind == "result").count(), 1);
}
