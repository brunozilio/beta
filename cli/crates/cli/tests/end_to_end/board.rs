use super::{NOTES, Unplugged, World, host_on, mock, plugged, scripted};
use ::commands::App;
use builtin::tools::lsp::bundle::{Bundle, Launch, Runtime};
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
    boarded_with(world, asked, inbox)
}

fn boarded_with(world: &World, asked: &Asked, inbox: Inbox) -> Vec<Value> {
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
        ["menu", "mentions", "account", "model", "menu", "mentions"]
    );
    let served = (field(&events[2], "provider"), field(&events[2], "from"));
    assert_eq!(served, ("mock", "server"));
    assert_eq!(field(&events[3], "model"), mock::MODEL);
    let arguments = events[4].get("arguments").unwrap();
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
            "menu", "mentions", "account", "model", "busy", "dialog", "busy", "done"
        ]
    );
    assert_eq!(field(&events[5], "kind"), "tabs");
    assert_eq!(
        events[7].to_json(),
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

#[test]
fn a_mode_line_is_what_the_next_tool_call_is_judged_by() {
    let world = World::default();
    let events = boarded(
        &world,
        &asked("demo edit", "default"),
        &[r#"{"type":"mode","mode":"bypass"}"#],
    );
    assert!(!kinds(&events).contains(&"permission"));
    assert!(world.disk.exists(NOTES));
}

#[test]
fn an_mcp_token_asked_in_a_hidden_field_is_kept_in_the_vault_and_never_said_back() {
    let world = World::default();
    world.bench.answer(
        404,
        &[r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32601,"message":"Method not found"}}"#],
    );
    world.bench.answer(
        200,
        &[r#"{"jsonrpc":"2.0","id":2,"result":{"protocolVersion":"2025-06-18"}}"#],
    );
    world.bench.answer(202, &[]);
    world.bench.answer(
        200,
        &[r#"{"jsonrpc":"2.0","id":3,"result":{"tools":[{"name":"get_issue","description":"Read an issue."}]}}"#],
    );
    let typed = r#"{"type":"console","id":1,"value":"s3cret-pasted"}"#;
    let line = "/tools add tracker https://mcp.test/mcp token";
    let events = boarded(&world, &asked(line, "default"), &[typed]);
    let asked = events.iter().find(|event| field(event, "type") == "dialog");
    assert_eq!(field(asked.unwrap(), "kind"), "secret");
    let done = events.iter().find(|event| field(event, "type") == "done");
    assert_eq!(done.unwrap().get("ok"), Some(&Value::Bool(true)));
    let said = world.sink.text();
    assert!(!said.contains("s3cret-pasted"), "{said}");
    let saved = world.disk.read("/home/config.json").unwrap();
    assert!(
        saved.contains("tracker") && !saved.contains("s3cret-pasted"),
        "{saved}"
    );
    let kept = world.disk.read("/home/grants.json").unwrap();
    assert!(kept.contains("s3cret-pasted"), "{kept}");
}

#[test]
fn a_command_left_running_is_told_as_a_job_beside_the_turn() {
    let world = World::default();
    let allow = r#"{"type":"permission","id":1,"allow":true}"#;
    let events = boarded(&world, &asked("demo background", "default"), &[allow]);
    let jobs = events.iter().filter(|event| field(event, "type") == "job");
    let jobs: Vec<&Value> = jobs.collect();
    assert_eq!(field(jobs[0], "id"), "bg_1");
    assert_eq!(field(jobs[0], "command"), "npm start");
}

const TELL: &str = r#"{"type":"tell","thread":"explore-1","text":"and the tests?"}"#;

fn prompts(events: &[Value]) -> Vec<&str> {
    let begun = events
        .iter()
        .filter(|event| field(event, "type") == "agent_start");
    begun.map(|event| field(event, "prompt")).collect()
}

#[test]
fn an_agent_is_told_whole_with_its_thread_and_goes_on_when_the_person_writes_to_it() {
    let world = World::default();
    let inbox = Inbox::default();
    let (sink, writes) = (world.sink.clone(), inbox.clone());
    let person = std::thread::spawn(move || {
        while !sink.text().contains(r#""type":"agent_done""#) {
            std::thread::yield_now();
        }
        writes.take(TELL);
        writes.close();
    });
    let events = boarded_with(&world, &asked("demo agents", "bypass"), inbox);
    person.join().unwrap();
    let own = |event: &&Value| field(event, "thread") == "explore-1";
    let inside: Vec<&Value> = events.iter().filter(own).collect();
    let call = |kind: &str| {
        let found = inside.iter().find(|event| field(event, "type") == kind);
        found.map_or("", |event| field(event, "id"))
    };
    assert!(!call("tool_use").is_empty());
    assert_eq!(call("tool_use"), call("tool_result"));
    assert!(inside.iter().any(|event| field(event, "type") == "text"));
    let begun = prompts(&events);
    assert_eq!(begun.len(), 2);
    assert!(begun[0].starts_with("List the top level"));
    assert_eq!(begun[1], "and the tests?");
    let kinds = kinds(&events);
    let carrying = kinds.iter().position(|kind| *kind == "carrying").unwrap();
    let first = kinds.iter().position(|kind| *kind == "result").unwrap();
    assert!(first < carrying, "{kinds:?}");
    let last = events.last().unwrap();
    assert_eq!(
        (field(last, "type"), field(last, "line")),
        ("done", "/agent")
    );
}

#[test]
fn what_the_person_writes_reaches_that_agent_whenever_it_arrives_and_no_other() {
    for _ in 0..20 {
        let world = World::default();
        boarded(&world, &asked("demo agents", "bypass"), &[TELL]);
        let tape = world.tape.lock().unwrap();
        let said = |turn: &&sdk::Turn| format!("{:?}", turn.messages);
        let heard: Vec<String> = tape.iter().map(|turn| said(&turn)).collect();
        let heard: Vec<&String> = heard
            .iter()
            .filter(|said| said.contains("and the tests?"))
            .collect();
        assert!(!heard.is_empty(), "nobody heard it");
        for said in heard {
            assert_eq!(said.matches("and the tests?").count(), 1, "{said}");
            assert!(!said.contains("demo agents"), "{said}");
        }
    }
}

#[test]
fn a_turn_that_touches_a_language_with_a_server_to_install_ends_without_offering_it() {
    let bundle = Bundle {
        language: "markdown",
        label: "Markdown",
        extensions: &[".md"],
        runtime: Runtime::Native,
        launch: Launch::Program(&["server"]),
        manifest: "server = \"md\"\nversion = \"1.0.0\"\nlicense = \"MIT\"\n\n[[archive]]\nplatform = \"any\"\nurl = \"https://x.test/md.tar.gz\"\nsha256 = \"00\"\nprogram = \"md\"\n",
        archive: &[],
    };
    let world = World {
        bundles: vec![bundle],
        ..World::default()
    };
    let events = boarded(&world, &asked("demo edit", "bypass"), &[]);
    assert!(world.disk.exists(NOTES));
    let kinds = kinds(&events);
    assert!(!kinds.contains(&"dialog"), "{kinds:?}");
    let result = kinds.iter().position(|kind| *kind == "result").unwrap();
    assert_eq!(kinds.last(), Some(&"done"));
    assert!(result < kinds.len() - 1);
}

const REVIEWED: &str = "/home/board/reviewed/task-1";

fn pushed(place: &'static str, mode: &str, (reviewed, allow): (bool, bool)) -> (Vec<Value>, bool) {
    let world = World {
        place,
        ..World::default()
    };
    if reviewed {
        world.disk.write(REVIEWED, "").unwrap();
    }
    let answer = format!(r#"{{"type":"permission","id":1,"allow":{allow}}}"#);
    let events = boarded(&world, &asked("demo push", mode), &[&answer]);
    let commands = world.disk.commands();
    let ran = commands.iter().any(|line| line.contains("git push"));
    let permission = |event: &Value| field(event, "type") == "permission";
    (events.into_iter().filter(permission).collect(), ran)
}

#[test]
fn a_push_from_a_task_whose_review_has_not_ended_is_asked_in_every_mode_and_never_blocked() {
    let task = "/home/board/tasks/task-1";
    for mode in ["default", "accept_edits", "bypass"] {
        for allow in [true, false] {
            let (asked, ran) = pushed(task, mode, (false, allow));
            assert_eq!((asked.len(), ran), (1, allow), "{mode}");
            let why = field(&asked[0], "reason");
            assert!(why.contains("the review guardrail asks"), "{mode}: {why}");
        }
    }
    assert_eq!(pushed(task, "bypass", (true, true)), (Vec::new(), true));
    let (asked, _) = pushed(task, "accept_edits", (true, true));
    assert_eq!((asked.len(), field(&asked[0], "reason")), (1, ""));
    assert_eq!(pushed("", "bypass", (false, true)), (Vec::new(), true));
}
