use super::{BYPASS, NOTES, World, all_ok, handle, opened, played, with_app};
use builtin::hooks::guardrails::checkouts;
use sdk::hook::{By, Core, Event, HookCtx, HookResult, Llm, SpanRef, TurnRef};
use sdk::ports::Files;
use std::sync::Mutex;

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
fn on_the_screen_a_bang_shows_only_the_output_since_the_line_is_already_echoed() {
    let world = World::default();
    world.disk.output(0, "README.md\n");
    let result = with_app(&world, 0, true, |app| {
        app.interactive = true;
        handle(app, "!ls")
    });
    assert_eq!(result, Ok(()));
    let shown = world.sink.text();
    assert!(shown.contains("    README.md"), "{shown}");
    assert!(!shown.contains("! ls"), "{shown}");
}

#[test]
fn with_suggestions_on_a_bang_asks_the_small_model_for_the_next_command() {
    let world = World::default();
    world.disk.output(0, "README.md\n");
    let result = with_app(&world, 0, true, |app| {
        app.interactive = true;
        handle(app, "!ls")?;
        handle(app, "/suggest on")?;
        handle(app, "!pwd")
    });
    assert_eq!(result, Ok(()));
    let suggester = builtin::prompts::SUGGESTER;
    let tape = world.tape.lock().unwrap();
    let asked: Vec<String> = tape
        .iter()
        .filter(|turn| turn.system == suggester)
        .map(|turn| format!("{:?}", turn.messages))
        .collect();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(
        asked[0].contains("<bash-input>ls</bash-input>"),
        "{asked:?}"
    );
    assert!(
        asked[0].contains("<bash-input>pwd</bash-input>"),
        "{asked:?}"
    );
}

#[test]
fn a_request_in_words_asks_the_small_model_with_the_last_command_ran() {
    let world = World::default();
    let results = with_app(&world, 0, true, |app| {
        app.interactive = true;
        let first = app.command_for("pegar o meu ip externo");
        handle(app, "!curl ifconfig.me")?;
        let second = app.command_for("sem formatação");
        let quiet = app.draft_command("ping meu ip");
        Ok::<_, String>((first, second, quiet))
    });
    let (first, second, quiet) = results.unwrap();
    assert!(first.unwrap().is_some());
    assert!(second.unwrap().is_some());
    assert_eq!(quiet, Ok(None));
    let commander = builtin::prompts::COMMANDER;
    let tape = world.tape.lock().unwrap();
    let asked: Vec<String> = tape
        .iter()
        .filter(|turn| turn.system == commander)
        .map(|turn| format!("{:?}", turn.messages))
        .collect();
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(asked[0].contains("<request>pegar o meu ip externo</request>"));
    assert!(!asked[0].contains("<previous>"));
    assert!(
        asked[1].contains("<previous>curl ifconfig.me</previous>"),
        "{asked:?}"
    );
    assert!(asked[1].contains("<platform>macos aarch64</platform>"));
}

#[test]
fn a_long_bang_output_shows_every_line() {
    let world = World::default();
    let lines: String = (1..=40).map(|n| format!("line {n}\n")).collect();
    world.disk.output(0, &lines);
    let result = with_app(&world, 0, true, |app| {
        app.interactive = true;
        handle(app, "!seq 40")
    });
    assert_eq!(result, Ok(()));
    let shown = world.sink.text();
    assert!(shown.contains("line 1\n"), "{shown}");
    assert!(shown.contains("line 40"), "{shown}");
    assert!(!shown.contains("ctrl+o"), "{shown}");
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
    for (path, text) in [
        ("/work/pay/.git/HEAD", ""),
        ("/work/docs/readme.md", ""),
        ("/work/tree/.git", ""),
        ("/work/api/.git", "gitdir: ../.git/modules/api\n"),
        (
            "/work/copy/.git",
            "gitdir: /work/.git/modules/api/worktrees/ABC-1\n",
        ),
    ] {
        world.disk.write(path, text).unwrap();
    }
    let guards = builtin::hooks::guardrails::all(
        checkouts(&world.disk, "/work"),
        &json::Value::Null,
        "/home/me",
        "/home/me/.store",
    );
    let names: Vec<&str> = guards.hooks.iter().map(|each| each.name()).collect();
    assert_eq!(names.last(), Some(&"worktree"));
    let held = |path: &str| {
        let paths = [path.to_string()];
        let attempt = sdk::Attempt {
            tool: "Edit",
            args: &json::Value::Null,
            read_only: false,
            edits: true,
            paths: &paths,
            root: "/work",
            files: &world.disk,
            skill: None,
        };
        refused(&world, &guards.hooks, &attempt)
    };
    assert!(held("pay/src/lib.rs"));
    assert!(!held(&toolbox::brand::fill(
        "pay/{folder}/worktrees/ABC-1/src/lib.rs"
    )));
    assert!(!held("docs/readme.md"));
    assert!(!held("tree/src/lib.rs"));
    assert!(held("api/src/Main.java"));
    assert!(!held(&toolbox::brand::fill(
        "api/{folder}/worktrees/ABC-1/src/Main.java"
    )));
    assert!(!held("copy/src/Main.java"));
    assert!(held(&toolbox::brand::fill("pay/{folder}/settings.json")));
}

#[test]
fn with_nobody_to_approve_the_edit_scenario_changes_nothing() {
    let world = World::default();
    all_ok(&played(&world, 0, &["demo edit"]));
    assert!(!world.disk.exists(NOTES));
    let shown = world.sink.text();
    assert!(shown.contains("no one can give it in this run"), "{shown}");
    assert!(!shown.contains("declined this call"), "{shown}");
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
    world.disk.output(0, "");
    world.disk.output(3, "");
    all_ok(&played(&world, BYPASS, &["demo guardrails"]));
    let shown = world.sink.text();
    for guardrail in ["workspace", "secrets", "retry"] {
        assert!(
            shown.contains(&format!("the {guardrail} guardrail")),
            "{guardrail}: {shown}"
        );
    }
    let commands = world.disk.commands();
    assert_eq!(commands.len(), 2);
    assert!(commands[1].starts_with("exit 3\n"), "{commands:?}");
    assert!(world.disk.commands()[0].starts_with("for tool in"));
}

#[test]
fn the_background_scenario_starts_reads_and_stops_a_server_that_bash_refused() {
    let world = World::default();
    world.disk.output(0, "");
    world.disk.output(0, "listening on 3000");
    all_ok(&played(&world, BYPASS, &["demo background"]));
    let shown = world.sink.text();
    assert!(shown.contains("the foreground guardrail"), "{shown}");
    assert!(shown.contains("Started bg_1"), "{shown}");
    assert!(shown.contains("listening on 3000"), "{shown}");
    assert_eq!(world.disk.commands()[1..], ["npm start"]);
    assert!(world.disk.commands()[0].starts_with("for tool in"));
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

struct Still;

impl Core for Still {
    fn messages(&self) -> Vec<sdk::Message> {
        Vec::new()
    }

    fn skills(&self) -> Vec<String> {
        Vec::new()
    }

    fn llm(&self, _request: Llm) -> Result<String, String> {
        Err("no model here".to_string())
    }

    fn tool(&self, _name: &str, _args: &json::Value) -> Result<String, String> {
        Err("no tool here".to_string())
    }

    fn fire(&self, _event: &Event) -> HookResult {
        HookResult::default()
    }
}

fn refused(world: &World, hooks: &[Box<dyn sdk::Hook>], attempt: &sdk::Attempt) -> bool {
    let (screen, shelf) = (testkit::Screen::default(), testkit::Shelf::default());
    let tools = sdk::ToolCtx {
        root: "/work",
        agent: "main",
        files: &world.disk,
        shell: &world.disk,
        front: &screen,
        http: &world.bench,
        clock: &world.bench,
        random: &world.bench,
        vault: &shelf,
        core: None,
    };
    let metadata = Mutex::new(json::Value::Null);
    let ctx = HookCtx {
        session: "session",
        metadata: &metadata,
        turn: TurnRef::default(),
        thread: "main",
        main: true,
        by: By::Agent("main"),
        root: "/work",
        tools: &tools,
        core: &Still,
        span: SpanRef::default(),
    };
    let event = Event::PreToolUse { attempt, past: &[] };
    let answers = hooks.iter().map(|hook| hook.run(&ctx, &event));
    answers.flatten().any(|answer| answer.block.is_some())
}
