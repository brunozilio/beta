use crate::app::{App, parts, rails};
use crate::commands::handle;
use crate::mock::Offline;
use crate::mock::{self, Mock};
use crate::screen::Screen;
use harness::{Host, Session};
use sdk::Platform;
use sdk::ports::Files;
use std::io::{self, Write};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use testkit::{Bench, Memory};
use ui::terminal::Terminal;
use ui::theme::strip;

const BYPASS: usize = 3;
const NOTES: &str = "/work/beta-demo/notes.md";

#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<u8>>>);

impl Sink {
    fn text(&self) -> String {
        strip(&String::from_utf8_lossy(&self.0.lock().unwrap()))
    }
}

impl Write for Sink {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct World {
    bench: Bench,
    disk: Memory,
    sink: Sink,
}

fn played(world: &World, mode: usize, inputs: &[&str]) -> Vec<Result<(), String>> {
    opened(world, mode, true, inputs)
}

fn opened(world: &World, mode: usize, model: bool, inputs: &[&str]) -> Vec<Result<(), String>> {
    let ui = Arc::new(Mutex::new(Terminal::new(
        world.sink.clone(),
        Vec::new(),
        false,
    )));
    let screen = Screen::new(Arc::clone(&ui));
    let http = Offline {
        real: &world.bench,
        pace: Duration::ZERO,
    };
    let host = Host {
        files: &world.disk,
        shell: &world.disk,
        front: &screen,
        http: &http,
        clock: &world.bench,
        random: &world.bench,
        browser: &world.bench,
        callback: &world.bench,
        platform: Platform {
            os: "macos".to_string(),
            arch: "aarch64".to_string(),
        },
        root: "/work".to_string(),
        home: "/home".to_string(),
    };
    let mut scripted = parts(Vec::new());
    scripted.providers.push(Box::new(Mock));
    let mut session = Session::open(scripted, rails(&world.disk, "/work"), &host).unwrap();
    if model {
        let key = [("key".to_string(), "test".to_string())];
        session.connect(mock::ID, &key).unwrap();
        session.set_model(mock::MODEL).unwrap();
    }
    let mut app = App::new(ui, &screen, &host, session, false);
    app.session.mode().store(mode, Ordering::SeqCst);
    inputs.iter().map(|input| handle(&mut app, input)).collect()
}

fn all_ok(results: &[Result<(), String>]) {
    for result in results {
        assert_eq!(result, &Ok(()));
    }
}

#[test]
fn a_first_run_has_no_model_and_a_prompt_says_to_connect_one() {
    let world = World::default();
    let results = opened(&world, 0, false, &["hello", "/status"]);
    assert!(
        results[0]
            .as_ref()
            .unwrap_err()
            .contains("connect a provider")
    );
    assert!(!world.sink.text().contains("mock"));
}

#[test]
fn a_bang_runs_the_command_without_asking_the_model_and_shows_its_output() {
    let world = World::default();
    world.disk.output(1, "nothing to commit\n");
    all_ok(&played(&world, 0, &["!git status", "!true"]));
    assert_eq!(world.disk.commands(), vec!["git status", "true"]);
    assert!(world.bench.requests().is_empty());
    let shown = world.sink.text();
    assert!(shown.contains("! git status\nnothing to commit\n(exit 1)"));
    assert!(shown.contains("! true\n(no output)"));
}

#[test]
fn the_edit_scenario_really_creates_and_edits_the_file_when_allowed() {
    let world = World::default();
    all_ok(&played(&world, BYPASS, &["demo edit"]));
    assert!(
        world
            .disk
            .read(NOTES)
            .unwrap()
            .contains("first line, edited by the agent")
    );
    assert!(world.sink.text().contains("Done: the file was created"));
}

#[test]
fn in_a_git_checkout_an_edit_outside_a_worktree_is_stopped_even_in_bypass_mode() {
    let world = World::default();
    world
        .disk
        .write("/work/.git/HEAD", "ref: refs/heads/main")
        .unwrap();
    all_ok(&played(&world, BYPASS, &["demo edit"]));
    assert!(!world.disk.exists(NOTES));
    assert!(world.sink.text().contains("the worktree guardrail"));
}

#[test]
fn every_checkout_under_the_workspace_is_protected_and_a_worktree_is_not_one() {
    let world = World::default();
    for path in [
        "/work/pay/.git/HEAD",
        "/work/docs/readme.md",
        "/work/tree/.git",
    ] {
        world.disk.write(path, "").unwrap();
    }
    let rails = rails(&world.disk, "/work");
    let names: Vec<&str> = rails.iter().map(|each| each.name()).collect();
    assert_eq!(names.last(), Some(&"worktree"));
    let held = |path: &str| {
        let paths = [path.to_string()];
        let attempt = sdk::Attempt {
            tool: "edit_file",
            args: &json::Value::Null,
            read_only: false,
            edits: true,
            paths: &paths,
            root: "/work",
        };
        rails.iter().any(|each| each.check(&attempt, &[]).is_err())
    };
    assert!(held("pay/src/lib.rs"));
    assert!(!held("pay/.beta/worktrees/ABC-1/src/lib.rs"));
    assert!(!held("docs/readme.md"));
    assert!(!held("tree/src/lib.rs"));
}

#[test]
fn with_nobody_to_approve_the_edit_scenario_changes_nothing() {
    let world = World::default();
    all_ok(&played(&world, 0, &["demo edit"]));
    assert!(!world.disk.exists(NOTES));
    assert!(world.sink.text().contains("declined this call"));
}

#[test]
fn plan_mode_refuses_the_edit_and_says_to_plan_first() {
    let world = World::default();
    all_ok(&played(&world, 2, &["demo edit"]));
    assert!(!world.disk.exists(NOTES));
    assert!(world.sink.text().to_lowercase().contains("plan"));
}

#[test]
fn the_guardrails_scenario_is_stopped_four_times_even_in_bypass_mode() {
    let world = World::default();
    world.disk.output(3, "");
    all_ok(&played(&world, BYPASS, &["demo guardrails"]));
    let shown = world.sink.text();
    for guardrail in ["workspace", "secrets", "retry"] {
        assert!(
            shown.contains(&format!("the {guardrail} guardrail")),
            "{guardrail}: {shown}"
        );
    }
    assert_eq!(world.disk.commands(), vec!["exit 3"]);
}

#[test]
fn the_agents_scenario_runs_the_explore_agent_and_shows_its_report() {
    let world = World::default();
    world.disk.write("/work/README.md", "hi").unwrap();
    all_ok(&played(&world, 0, &["demo agents"]));
    let shown = world.sink.text();
    assert!(shown.contains("Done (1 tool use"), "{shown}");
    assert!(shown.contains("The explore agent reported back"));
}

#[test]
fn the_tasks_and_question_scenarios_run_to_the_end() {
    let world = World::default();
    all_ok(&played(&world, 0, &["demo tasks", "demo question"]));
    let shown = world.sink.text();
    assert!(shown.contains("All three tasks are done"));
    assert!(shown.contains("Thanks."));
}

#[test]
fn commands_answer_and_wrong_input_says_what_to_type() {
    let world = World::default();
    let results = played(
        &world,
        0,
        &[
            "/help",
            "/status",
            "/skills",
            "/context",
            "/effort high",
            "/login",
            "/clear",
            "/effort max",
            "/nope",
            "/model nobody:x",
            "/logout",
        ],
    );
    all_ok(&results[..7]);
    assert!(
        results[7]
            .as_ref()
            .unwrap_err()
            .contains("low, medium, high")
    );
    assert!(results[8].as_ref().unwrap_err().contains("/help"));
    assert!(results[9].as_ref().unwrap_err().contains("use one of"));
    assert!(results[10].is_err());
    let shown = world.sink.text();
    for expected in [
        "/commit",
        "mock:demo",
        "effort     medium",
        "copilot",
        "Effort set to high",
    ] {
        assert!(shown.contains(expected), "{expected}: {shown}");
    }
}

#[test]
fn a_skill_typed_as_a_command_reaches_the_model_with_its_instructions() {
    let world = World::default();
    all_ok(&played(&world, 0, &["/commit"]));
    let saved = world.disk.read("/home/config.json").unwrap();
    assert!(saved.contains("mock"));
    let sessions = world.disk.list("/home/sessions").unwrap();
    let log = world.disk.read(&sessions[0].path).unwrap();
    assert!(log.contains("\"type\":\"reminder\"") && log.contains("Conventional Commit"));
}

#[test]
fn a_side_question_is_answered_and_not_saved() {
    let world = World::default();
    let results = played(&world, 0, &["/btw what is this?", "/btw"]);
    assert_eq!(results[0], Ok(()));
    assert!(results[1].is_err());
    assert!(
        world
            .sink
            .text()
            .contains("A side answer from the mock model")
    );
    assert!(world.disk.list("/home/sessions").unwrap().is_empty());
}

#[test]
fn login_without_a_name_and_nobody_to_pick_lists_the_providers() {
    let world = World::default();
    all_ok(&played(&world, 0, &["/login"]));
    let shown = world.sink.text();
    let starts = |name: &str| {
        shown
            .lines()
            .any(|line| line.trim_start().starts_with(name))
    };
    assert!(shown.contains("Connect one with /login <provider>."));
    assert!(starts("kiro "), "{shown}");
}

#[test]
fn an_api_key_typed_in_the_command_is_refused_and_never_used() {
    let world = World::default();
    let results = played(&world, 0, &["/login grok sk-typed", "/login grok key"]);
    let refused = results[0].as_ref().unwrap_err();
    assert!(refused.contains("/login grok key") && refused.contains("GROK_API_KEY"));
    assert!(
        results[1]
            .as_ref()
            .unwrap_err()
            .contains("no key was given")
    );
    assert!(
        !world
            .disk
            .read("/home/config.json")
            .unwrap()
            .contains("sk-typed")
    );
}

#[test]
fn setting_commands_stay_out_of_the_conversation_and_the_rest_are_shown() {
    for input in [
        "/login",
        "/login kiro",
        "/model x",
        "/effort low",
        "/logout kiro",
    ] {
        assert!(crate::commands::quiet(input), "{input}");
    }
    for input in ["/help", "/status", "hello /model", "/models"] {
        assert!(!crate::commands::quiet(input), "{input}");
    }
}

#[test]
fn compact_summarizes_the_older_conversation_and_says_when_there_is_nothing_to_do() {
    let world = World::default();
    let results = played(
        &world,
        0,
        &["/compact", "hello", "hello again", "/compact the names"],
    );
    all_ok(&results);
    let shown = world.sink.text();
    assert!(shown.contains("nothing to compact"), "{shown}");
    assert!(
        shown.contains("older conversation was summarized"),
        "{shown}"
    );
    let sessions = world.disk.list("/home/sessions").unwrap();
    let log = world.disk.read(&sessions[0].path).unwrap();
    assert!(
        log.lines()
            .next()
            .unwrap()
            .contains("summarized to save context"),
        "{log}"
    );
    assert_eq!(log.lines().count(), 2, "{log}");
}
