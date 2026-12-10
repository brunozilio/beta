mod mock;

use crate::app::App;
use crate::app::startup::{parts, rails};
use crate::commands::handle;
use crate::screen::Screen;
use harness::{Host, Session};
use mock::{Mock, Offline};
use sdk::Platform;
use sdk::ports::Files;
use std::cell::RefCell;
use std::io::{self, Write};
use std::rc::Rc;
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
    with_app(world, mode, model, |app| {
        inputs.iter().map(|input| handle(app, input)).collect()
    })
}

fn with_app<T>(
    world: &World,
    mode: usize,
    model: bool,
    act: impl FnOnce(&mut App<'_, Sink>) -> T,
) -> T {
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
    let services = Rc::new(RefCell::new(Vec::new()));
    let mut scripted = parts(&services);
    scripted.providers.push(Box::new(Mock));
    let mut session = Session::open(scripted, rails(&world.disk, "/work"), &host).unwrap();
    if model {
        let key = [("key".to_string(), "test".to_string())];
        session.connect(mock::ID, &key).unwrap();
        session.set_model(mock::MODEL).unwrap();
    }
    let mut app = App::new(ui, &screen, &host, (session, services), false);
    app.session.mode().store(mode, Ordering::SeqCst);
    act(&mut app)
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
    let shown = world.sink.text();
    assert!(shown.contains("model      no model chosen"), "{shown}");
    assert!(!shown.contains("mock:"), "{shown}");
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
fn the_background_scenario_starts_reads_and_stops_a_server_that_bash_refused() {
    let world = World::default();
    world.disk.output(0, "listening on 3000");
    all_ok(&played(&world, BYPASS, &["demo background", "/tasks"]));
    let shown = world.sink.text();
    assert!(shown.contains("the foreground guardrail"), "{shown}");
    assert!(shown.contains("Started bg_1"), "{shown}");
    assert!(shown.contains("listening on 3000"), "{shown}");
    assert!(shown.contains("bg_1  npm start · stopped"), "{shown}");
    assert_eq!(world.disk.commands(), vec!["npm start"]);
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
            "/status",
            "/skills",
            "/context",
            "/effort high",
            "/connect",
            "/clear",
            "/effort ultra",
            "/nope",
            "/model nobody:x",
            "/status",
        ],
    );
    all_ok(&results[..6]);
    assert!(
        results[6]
            .as_ref()
            .unwrap_err()
            .contains("low, medium, high, xhigh, max")
    );
    assert!(results[7].as_ref().unwrap_err().contains("Type /"));
    assert!(results[8].as_ref().unwrap_err().contains("use one of"));
    all_ok(&results[9..]);
    let shown = world.sink.text();
    for expected in [
        "/commit",
        "mock:demo",
        "effort     medium",
        "copilot",
        "Effort set to high",
        "Context usage",
        "System prompt:",
        "Free space:",
    ] {
        assert!(shown.contains(expected), "{expected}: {shown}");
    }
}

#[test]
fn effort_without_a_level_keeps_the_current_one_when_nothing_is_picked() {
    let world = World::default();
    all_ok(&played(&world, 0, &["/effort xhigh", "/effort"]));
    assert!(world.sink.text().contains("Effort set to xhigh"));
    assert!(
        world
            .disk
            .read("/home/config.json")
            .unwrap()
            .contains("xhigh")
    );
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
    let saved = world.disk.list("/home/sessions").unwrap_or_default();
    assert!(saved.is_empty());
}

#[test]
fn connect_without_a_name_and_nobody_to_pick_lists_the_providers_with_the_connected_marked() {
    let world = World::default();
    all_ok(&played(&world, 0, &["/connect"]));
    let shown = world.sink.text();
    let starts = |name: &str| {
        shown
            .lines()
            .any(|line| line.trim_start().starts_with(name))
    };
    assert!(shown.contains("Connect one with /connect <provider>."));
    assert!(starts("kiro "), "{shown}");
    assert!(!shown.contains("copilot ✓"), "{shown}");
}

#[test]
fn an_api_key_typed_in_the_command_is_refused_and_never_used() {
    let world = World::default();
    let results = played(&world, 0, &["/connect grok sk-typed", "/connect grok key"]);
    let refused = results[0].as_ref().unwrap_err();
    assert!(refused.contains("/connect grok key") && refused.contains("GROK_API_KEY"));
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
        "/connect",
        "/connect kiro",
        "/connect kiro off",
        "/model x",
        "/effort low",
    ] {
        assert!(crate::commands::quiet(input), "{input}");
    }
    for input in ["/context", "/status", "hello /model", "/models", "/login"] {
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

const MCP_READY: &str = r#"{"jsonrpc":"2.0","id":1,"result":{}}"#;
const MCP_TOOLS: &str = r#"{"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"get_issue","description":"Read an issue."}]}}"#;

#[test]
fn connector_adds_an_mcp_server_after_reaching_it_keeps_it_in_the_settings_and_removes_it() {
    let world = World::default();
    world.bench.answer(200, &[MCP_READY]);
    world.bench.answer(202, &[]);
    world.bench.answer(200, &[MCP_TOOLS]);
    let inputs = [
        "/connector",
        "/connector add tracker https://mcp.test/mcp",
        "/connector",
        "/connector remove tracker",
        "/connector remove tracker",
    ];
    let results = played(&world, 0, &inputs);
    all_ok(&results[..4]);
    assert!(results[4].as_ref().unwrap_err().contains("no connector"));
    let shown = world.sink.text();
    assert!(shown.contains("No service is connected."));
    assert!(shown.contains("Connected tracker: 1 tools: get_issue"));
    assert!(shown.contains("tracker      MCP   https://mcp.test/mcp  ready"));
    assert!(
        !world
            .disk
            .read("/home/config.json")
            .unwrap()
            .contains("tracker")
    );
}

#[test]
fn connector_refuses_a_typed_token_a_plain_address_and_a_server_that_does_not_answer() {
    let world = World::default();
    let inputs = [
        "/connector add tracker https://mcp.test/mcp s3cret-value",
        "/connector add tracker http://mcp.test/mcp",
        "/connector add tracker https://mcp.test/mcp MISSING_BETA_TEST_TOKEN",
        "/connector add tracker https://mcp.test/mcp",
        "/connector add tracker",
    ];
    let results = played(&world, 0, &inputs);
    let said = |at: usize| results[at].as_ref().unwrap_err().clone();
    assert!(said(0).contains("environment variable") && !said(0).contains("s3cret"));
    assert!(said(1).contains("https://"));
    assert!(said(2).contains("MISSING_BETA_TEST_TOKEN"));
    assert!(said(3).contains("network"));
    assert!(said(4).contains("address of the MCP server"));
    let saved = world.disk.read("/home/config.json").unwrap();
    assert!(!saved.contains("tracker"));
}

#[test]
fn connector_offers_the_known_services_and_connects_one_after_the_service_accepts_the_token() {
    let world = World::default();
    world.bench.reply(200, "{}");
    world.bench.reply(401, "bad token");
    let inputs = [
        "/connector",
        "/connector add zephyr PATH",
        "/connector add jira",
        "/connector add figma PATH",
        "/connector",
        "/connector add jira jira.test PATH",
    ];
    let results = played(&world, 0, &inputs);
    assert_eq!(
        (&results[0], &results[1], &results[4]),
        (&Ok(()), &Ok(()), &Ok(()))
    );
    assert!(
        results[2]
            .as_ref()
            .unwrap_err()
            .contains("/connector add jira https://")
    );
    assert!(results[3].as_ref().unwrap_err().contains("401"));
    let shown = world.sink.text();
    assert!(shown.contains(
        "Not connected yet: jira, zephyr, confluence, figma, sonarqube, veracode, datadog."
    ));
    assert!(shown.contains("zephyr       REST  https://api.zephyrscale.smartbear.com/v2  ready"));
    assert!(
        shown.contains("Not connected yet: jira, confluence, figma, sonarqube, veracode, datadog.")
    );
    let saved = world.disk.read("/home/config.json").unwrap();
    assert!(saved.contains(r#""token":"PATH""#) && saved.contains("/testcases"));
    assert!(!saved.contains("figma"));
    assert!(results[5].as_ref().unwrap_err().contains("did not accept"));
}

#[test]
fn browser_without_a_settings_folder_says_so_instead_of_writing_anywhere() {
    let world = World::default();
    let results = played(&world, 0, &["/browser"]);
    assert!(results[0].as_ref().unwrap_err().contains("settings folder"));
}

#[test]
fn an_mcp_server_is_named_after_its_address() {
    use crate::connectors::server::named;
    assert_eq!(named("https://mcp.deepwiki.com/mcp"), "deepwiki");
    assert_eq!(named("mcp.my-team.example.com:8443/v1"), "example");
    assert_eq!(named("localhost:3000/mcp"), "localhost");
    assert_eq!(named(""), "mcp");
}

#[test]
fn sonarqube_asks_where_it_runs_and_takes_a_cloud_or_a_typed_address() {
    let world = World::default();
    world.bench.reply(200, "{}");
    let inputs = [
        "/connector add sonarqube",
        "/connector add sonarqube sonarcloud.io PATH",
        "/connector add figma",
    ];
    let results = played(&world, 0, &inputs);
    let asked = results[0].as_ref().unwrap_err();
    assert!(asked.contains("/connector add sonarqube https://sonar.example.com"));
    assert_eq!(results[1], Ok(()));
    assert!(results[2].as_ref().unwrap_err().contains("FIGMA_TOKEN"));
    let saved = world.disk.read("/home/config.json").unwrap();
    assert!(saved.contains(r#""url":"https://sonarcloud.io""#));
}

#[test]
fn connect_off_disconnects_a_connected_provider_and_refuses_one_that_is_not() {
    let world = World::default();
    let results = played(&world, 0, &["/connect mock off", "/connect kiro off"]);
    assert_eq!(results[0], Ok(()));
    assert!(
        results[1]
            .as_ref()
            .unwrap_err()
            .contains("kiro is not connected")
    );
    assert!(world.sink.text().contains("Disconnected mock."));
    let saved = world.disk.read("/home/config.json").unwrap();
    assert!(!saved.contains("\"mock\""), "{saved}");
}

#[test]
fn exit_ends_the_session_and_nothing_else_asks_to_leave() {
    let world = World::default();
    let left = with_app(&world, 0, true, |app| {
        handle(app, "/status").unwrap();
        let before = app.leaving;
        handle(app, "/exit").unwrap();
        (before, app.leaving)
    });
    assert_eq!(left, (false, true));
}
