use super::{NOTES, World, mock};
use builtin::ai_providers::registry::registry;
use builtin::store::Store;
use cli::app::startup::{languages, parts};
use cli::print::{Asked, Format, Machine, Printer, once};
use harness::{Host, Session};
use json::Value;
use sdk::Platform;
use sdk::ports::{Files, Shell};
use std::sync::Arc;
use std::time::Duration;

fn asked(prompt: &str, mode: &str) -> Asked {
    Asked {
        prompt: prompt.to_string(),
        model: Some(mock::MODEL.to_string()),
        effort: Some("high".to_string()),
        mode: mode.to_string(),
        format: Format::Jsonl,
        settings: Vec::new(),
    }
}

type Signed<'a> = (builtin::signin::Signins<'a>, Vec<sdk::Instance<'a>>);

fn signed<'a>(host: &'a Host<'a>) -> Result<Signed<'a>, String> {
    let signins = builtin::signin::Signins::load(host.config.as_ref(), host.vault, host.env)?;
    let providers = signins.instances(registry())?;
    Ok((signins, providers))
}

fn printed(world: &World, asked: &Asked) -> Result<(), String> {
    let printer = Printer::new(world.sink.clone(), asked.format);
    let http = mock::Offline {
        real: &world.bench,
        pace: Duration::ZERO,
    };
    let files = store(world);
    let store = builtin::store::Overlaid {
        store: &files,
        given: asked.settings.clone(),
    };
    let vault = builtin::store::JsonVault {
        files: &world.disk,
        home: "/home".to_string(),
    };
    let host = Host {
        files: &world.disk,
        config: store.config()?,
        vault: &vault,
        shell: &world.disk,
        front: &printer,
        http: &http,
        clock: &world.bench,
        random: &world.bench,
        browser: &world.bench,
        callback: &world.bench,
        tracer: None,
        launcher: None,
        env: &world.disk,
        platform: Platform {
            os: "macos".to_string(),
            arch: "aarch64".to_string(),
        },
        root: "/work".to_string(),
        home: "/home".to_string(),
    };
    let services = builtin::tools::connector::Shared::default();
    let own = builtin::project::found(&world.disk, "/work");
    let mode = builtin::modes::Current::default();
    let (signins, providers) = signed(&host)?;
    let mut scripted = parts(providers, &services, &host, own, &Value::Null, &mode);
    let servers = builtin::tools::lsp::Servers::default();
    let _languages = languages(&mut scripted, servers, Vec::new());
    let tape = Arc::clone(&world.tape);
    scripted
        .providers
        .push(signins.instance(Arc::new(mock::Mock { tape }))?);
    let configured = builtin::store::configured(&host.home, asked.settings.clone());
    scripted.hooks.push(configured);
    let mut session = Session::open(scripted, &host)?;
    let key = [("key".to_string(), "test".to_string())];
    commands::signing::connect((&mut session, &signins, &host), mock::ID, &key)?;
    let machine = Machine {
        signins: &signins,
        clock: host.clock,
        shell: host.shell,
        kept: builtin::store::kept(host.files, &host.home),
    };
    once(&mut session, asked, &printer, (&machine, &mode))
}

fn events(world: &World, asked: &Asked) -> Vec<Value> {
    printed(world, asked).unwrap();
    let text = world.sink.text();
    text.lines()
        .map(|line| json::parse(line).unwrap())
        .collect()
}

fn field<'a>(event: &'a Value, key: &str) -> &'a str {
    event.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn number(event: &Value, path: &[&str]) -> f64 {
    let found = path.iter().try_fold(event, |value, key| value.get(key));
    found.and_then(Value::as_f64).unwrap_or(-1.0)
}

fn results(events: &[Value]) -> Vec<(String, bool)> {
    let results = events
        .iter()
        .filter(|event| field(event, "type") == "tool_result");
    let ok = |event: &Value| matches!(event.get("ok"), Some(Value::Bool(true)));
    results
        .map(|event| (field(event, "name").to_string(), ok(event)))
        .collect()
}

#[test]
fn print_mode_streams_jsonl_events_and_ends_with_the_result_of_the_turn() {
    let world = World::default();
    let events = events(&world, &asked("demo edit", "bypass"));
    let kinds: Vec<&str> = events.iter().map(|event| field(event, "type")).collect();
    let steps: Vec<(&str, &str)> = events
        .iter()
        .filter(|event| field(event, "type").starts_with("tool_"))
        .map(|event| (field(event, "type"), field(event, "name")))
        .collect();
    assert_eq!(
        steps,
        [
            ("tool_use", "Write"),
            ("tool_result", "Write"),
            ("tool_use", "Read"),
            ("tool_result", "Read"),
            ("tool_use", "Edit"),
            ("tool_result", "Edit"),
        ]
    );
    assert_eq!((kinds[0], kinds[kinds.len() - 2]), ("text", "text"));
    let input = events[1].get("input").unwrap();
    assert_eq!(field(input, "file_path"), "beta-demo/notes.md");
    assert!(results(&events).iter().all(|(_, ok)| *ok));
    let notes = Files::read(&world.disk, NOTES).unwrap();
    assert!(notes.contains("edited by the agent"));
    let result = events.last().unwrap();
    assert_eq!(field(result, "type"), "result");
    assert!(field(result, "text").starts_with("Done: the file was created"));
    assert_eq!(
        field(&events[kinds.len() - 2], "text"),
        field(result, "text")
    );
    the_result_counts_and_saves_like_an_interactive_turn(&world, result);
    assert_eq!(world.tape.lock().unwrap()[0].effort, "high");
    let config = store(&world).config().unwrap().unwrap();
    assert_eq!(field(&config, "model"), "");
}

fn store(world: &World) -> builtin::store::JsonFiles<'_> {
    builtin::store::JsonFiles {
        files: &world.disk,
        home: "/home".to_string(),
    }
}

fn the_result_counts_and_saves_like_an_interactive_turn(world: &World, result: &Value) {
    let session = field(result, "session");
    let usage = Files::read(&world.disk, &format!("/home/sessions/{session}.usage"));
    let usage = usage.unwrap();
    let records = usage
        .lines()
        .filter(|line| line.contains(r#""record":"turn""#));
    assert_eq!(records.count(), 1);
    let calls = usage.lines().filter(|line| !line.contains(r#""record""#));
    let calls = calls.count() as f64;
    assert_eq!(number(result, &["usage", "calls"]), calls);
    assert!(calls >= 4.0);
    assert!(number(result, &["usage", "input"]) > 0.0);
    assert_eq!(number(result, &["models", mock::MODEL]), calls);
    assert_eq!(number(result, &["tools", "Write"]), 1.0);
    assert_eq!(number(result, &["tools", "Edit"]), 1.0);
    assert!(number(result, &["duration_ms"]) >= 0.0);
    let saved = store(world).load(session).unwrap();
    assert_eq!(
        saved.last().unwrap().blocks,
        [sdk::Block::Text(field(result, "text").to_string())]
    );
}

#[test]
fn in_the_default_mode_a_call_that_needs_approval_is_refused_since_no_one_can_answer() {
    let world = World::default();
    let events = events(&world, &asked("demo edit", "default"));
    let results = results(&events);
    assert_eq!(results[0], ("Write".to_string(), false));
    let refused = events
        .iter()
        .find(|event| field(event, "type") == "tool_result");
    assert!(field(refused.unwrap(), "text").contains("no one can give it"));
    assert!(!world.disk.exists(NOTES));
    assert_eq!(field(events.last().unwrap(), "type"), "result");
}

#[test]
fn a_question_to_the_person_is_answered_with_an_error_that_says_to_decide_alone() {
    let world = World::default();
    let events = events(&world, &asked("demo question", "default"));
    let refused = events
        .iter()
        .find(|event| field(event, "type") == "tool_result");
    let refused = refused.unwrap();
    assert_eq!(field(refused, "name"), "AskUserQuestion");
    assert!(field(refused, "text").contains("decide on your own"));
}

#[test]
fn a_background_command_the_turn_started_is_stopped_before_the_run_ends() {
    let world = World::default();
    let events = events(&world, &asked("demo serve", "bypass"));
    assert_eq!(results(&events), [("Bash".to_string(), true)]);
    let jobs = world.disk.jobs();
    assert_eq!(jobs.len(), 1);
    assert!(jobs[0].exit.is_some(), "{jobs:?}");
}

#[test]
fn text_prints_only_the_final_answer_and_a_bad_mode_is_refused_before_any_call() {
    let world = World::default();
    let mut text = asked("demo edit", "bypass");
    text.format = Format::Text;
    printed(&world, &text).unwrap();
    assert_eq!(
        world.sink.text().trim_end(),
        "Done: the file was created, read and edited. Every step went through the permission mode and the guardrails."
    );
    let other = World::default();
    let refused = printed(&other, &asked("demo edit", "careless")).unwrap_err();
    assert!(
        refused.contains("default, accept_edits, plan, bypass"),
        "{refused}"
    );
    assert!(other.tape.lock().unwrap().is_empty());
}

fn reminded(world: &World, text: &str) -> bool {
    let tape = world.tape.lock().unwrap();
    let blocks = tape
        .iter()
        .flat_map(|turn| &turn.messages)
        .flat_map(|message| &message.blocks);
    let mut texts = blocks.filter_map(|block| match block {
        sdk::Block::Reminder(said) => Some(said.as_str()),
        sdk::Block::ToolResult { content, .. } => Some(content.as_str()),
        _ => None,
    });
    texts.any(|said| said.contains(text))
}

#[test]
fn a_setting_given_on_the_command_line_holds_for_the_run_and_is_never_saved() {
    const VERIFY: &str = "You changed files and ran nothing after the last change";
    let world = World::default();
    events(&world, &asked("demo edit", "bypass"));
    assert!(reminded(&world, VERIFY));
    let quiet = World::default();
    let mut without = asked("demo edit", "bypass");
    let off = json::parse(r#"{"verify":false,"background":false}"#).unwrap();
    without.settings = vec![("reminders".to_string(), off)];
    let result = events(&quiet, &without).pop().unwrap();
    assert_eq!(field(&result, "type"), "result");
    assert!(!reminded(&quiet, VERIFY));
    let saved = Files::read(&quiet.disk, "/home/config.json").unwrap();
    assert!(
        saved.contains("mock") && !saved.contains("reminders"),
        "{saved}"
    );
}

#[test]
fn the_meter_is_explained_by_default_and_stays_quiet_in_a_run_that_crosses_no_mark() {
    let line = sys::brand::fill("[{name}] turn ");
    let quiet = World::default();
    let mut unmetered = asked("demo edit", "bypass");
    unmetered.settings = vec![("meter".to_string(), Value::Bool(false))];
    events(&quiet, &unmetered);
    assert!(!reminded(&quiet, &line));
    assert!(
        !quiet.tape.lock().unwrap()[0]
            .system
            .contains("starts with [")
    );
    let world = World::default();
    let metered = asked("demo edit", "bypass");
    events(&world, &metered);
    assert!(!reminded(&world, &line));
    let tape = world.tape.lock().unwrap();
    assert!(
        tape[0]
            .system
            .contains(&sys::brand::fill("starts with [{name}]"))
    );
    drop(tape);
    let off = World::default();
    let mut both = metered.clone();
    let silent = json::parse(r#"{"meter":false}"#).unwrap();
    both.settings.push(("reminders".to_string(), silent));
    events(&off, &both);
    assert!(!reminded(&off, &line));
    assert!(!off.tape.lock().unwrap()[0].system.contains("starts with ["));
}
