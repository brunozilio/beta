use super::{Frozen, check};
use json::Value;
use sdk::Attempt;
use sdk::hook::{Event, Hook};
use testkit::Memory;

struct Held {
    tool: String,
    args: Value,
    paths: Vec<String>,
    edits: bool,
    read_only: bool,
    files: Memory,
}

impl Held {
    fn with_file(self, path: &str, text: &str) -> Held {
        sdk::ports::Files::write(&self.files, path, text).unwrap();
        self
    }

    fn get(&self) -> Attempt<'_> {
        Attempt {
            tool: &self.tool,
            args: &self.args,
            read_only: self.read_only,
            edits: self.edits,
            paths: &self.paths,
            root: "/work/app",
            files: &self.files,
            skill: None,
        }
    }
}

fn attempt(tool: &str, args: &str, paths: &[&str]) -> Held {
    Held {
        tool: tool.to_string(),
        args: json::parse(args).unwrap(),
        paths: paths.iter().map(|path| (*path).to_string()).collect(),
        edits: false,
        read_only: false,
        files: Memory::default(),
    }
}

fn read(paths: &[&str]) -> Held {
    Held {
        read_only: true,
        ..attempt("Read", "{}", paths)
    }
}

fn edit(paths: &[&str]) -> Held {
    Held {
        edits: true,
        ..attempt("Edit", "{}", paths)
    }
}

fn tree() -> String {
    toolbox::brand::fill("/work/app/{folder}/worktrees/ABC-1")
}

fn list() -> (String, String) {
    let tree = tree();
    (
        format!("{tree}.frozen"),
        "src/test/OrderIT.java\ncypress/e2e/orders/\n".to_string(),
    )
}

#[test]
fn frozen_tests_and_their_list_cannot_be_edited_but_the_code_can() {
    let tree = tree();
    let (path, text) = list();
    let frozen = |file: &str| edit(&[&format!("{tree}/{file}")]).with_file(&path, &text);
    let test = check(&frozen("src/test/OrderIT.java").get()).unwrap_err();
    assert!(test.contains("only a person changes a frozen test"));
    assert!(check(&frozen("cypress/e2e/orders/new.cy.ts").get()).is_err());
    let list = edit(&[&path]).with_file(&path, &text);
    assert!(check(&list.get()).is_err());
    assert!(check(&frozen("src/main/Order.java").get()).is_ok());
    let looked = read(&[&format!("{tree}/src/test/OrderIT.java")]).with_file(&path, &text);
    assert!(check(&looked.get()).is_ok());
}

#[test]
fn before_the_list_exists_the_tests_are_free_to_write() {
    let tree = tree();
    let free = edit(&[&format!("{tree}/src/test/OrderIT.java")]);
    assert!(check(&free.get()).is_ok());
    let first = edit(&[&format!("{tree}.frozen")]);
    assert!(check(&first.get()).is_ok());
}

#[test]
fn a_command_that_would_change_a_frozen_test_is_refused_and_one_that_reads_it_runs() {
    let tree = tree();
    let (path, text) = list();
    let folder = format!(r#""folder":"{tree}""#);
    let run = |command: &str| {
        attempt(
            "Bash",
            &format!(r#"{{"command":"{command}",{folder}}}"#),
            &[tree.as_str()],
        )
        .with_file(&path, &text)
    };
    assert!(check(&run("sed -i s/1/2/ src/test/OrderIT.java").get()).is_err());
    assert!(check(&run("rm ../ABC-1.frozen").get()).is_err());
    assert!(check(&run("cat src/test/OrderIT.java").get()).is_ok());
    assert!(check(&run("sed -i s/1/2/ src/main/Order.java").get()).is_ok());
}

#[test]
fn a_command_run_above_the_worktree_is_held_by_the_paths_it_names() {
    let (path, text) = list();
    let run = |command: &str| {
        attempt(
            "Bash",
            &format!(r#"{{"command":"{command}","folder":"/work"}}"#),
            &["/work"],
        )
        .with_file(&path, &text)
    };
    let tree = &toolbox::brand::fill("app/{folder}/worktrees/ABC-1");
    assert!(check(&run(&format!("sed -i s/1/2/ {tree}/src/test/OrderIT.java")).get()).is_err());
    assert!(check(&run(&format!("rm {tree}.frozen")).get()).is_err());
    assert!(check(&run(&format!("sed -i s/1/2/ {tree}/src/main/Order.java")).get()).is_ok());
}

#[test]
fn a_command_run_in_the_worktrees_folder_or_a_sibling_worktree_is_held_by_relative_paths() {
    let (path, text) = list();
    let run = |folder: &str, command: &str| {
        let args = format!(r#"{{"command":"{command}","folder":"{folder}"}}"#);
        check(
            &attempt("Bash", &args, &[folder])
                .with_file(&path, &text)
                .get(),
        )
    };
    let above = toolbox::brand::fill("/work/app/{folder}/worktrees");
    let sibling = format!("{above}/XYZ-2");
    assert!(run(&above, "sed -i s/1/2/ ABC-1/src/test/OrderIT.java").is_err());
    assert!(run(&above, "rm ABC-1.frozen").is_err());
    assert!(run(&above, "patch -p1 < fix.patch").is_err());
    assert!(run(&sibling, "sed -i s/1/2/ ../ABC-1/src/test/OrderIT.java").is_err());
    assert!(run(&sibling, "rm ../ABC-1.frozen").is_err());
    assert!(run(&sibling, "sed -i s/1/2/ src/test/OrderIT.java").is_ok());
    assert!(run(&above, "sed -i s/1/2/ ABC-1/src/main/Order.java").is_ok());
}

fn ran(command: &str) -> Result<(), String> {
    let tree = tree();
    let (path, text) = list();
    let args = json::Value::Object(vec![(
        "command".to_string(),
        json::Value::String(command.to_string()),
    )]);
    let held = attempt("Bash", &args.to_json(), &[tree.as_str()]).with_file(&path, &text);
    check(&held.get())
}

#[test]
fn a_frozen_test_named_by_a_pattern_a_way_around_or_an_unknown_program_is_refused() {
    for changing in [
        "perl -pi -e 's/1/2/' src/test/OrderIT.java",
        "rm src/test/OrderIT.jav?",
        "rm src/test/Order*",
        "rm src/main/../test/OrderIT.java",
        "rm -rf src/test",
        "rm -rf src/te*",
        "mv src src.old",
        "echo x > src/test/OrderIT.java",
        "cat a >> 'src/test/OrderIT.java'",
        "cp a.java src/test/OrderIT.java",
        "truncate -s 0 cypress/e2e/orders/new.cy.ts",
        "rm cypress/e2e/orders/*.ts",
        "sh -c 'sed -i s/1/2/ src/test/OrderIT.java'",
        "rm ../ABC-1.froze?",
    ] {
        let reason = ran(changing).unwrap_err();
        assert!(reason.contains("is frozen"), "{changing}");
    }
}

#[test]
fn a_program_that_rewrites_files_without_naming_them_is_not_run_beside_frozen_tests() {
    for hidden in [
        "git apply fix.patch",
        "git checkout -- .",
        "git restore .",
        "git stash",
        "patch -p1 < fix.patch",
        "python3 -c \"open('x','w')\"",
    ] {
        let reason = ran(hidden).unwrap_err();
        assert!(
            reason.contains("can rewrite files it does not name"),
            "{hidden}"
        );
    }
}

#[test]
fn running_reading_and_committing_a_frozen_test_still_works() {
    for fine in [
        "npx cypress run --spec cypress/e2e/orders/new.cy.ts",
        "mvn -Dtest=OrderIT test",
        "git add src/test/OrderIT.java && git commit -m 'test: order'",
        "make test 2>&1 | tail -20",
        "rm -rf target",
        "rm src/main/Old.java && touch src/main/New.java",
        "grep -c x src/test/OrderIT.java > /tmp/count",
    ] {
        assert_eq!(ran(fine), Ok(()), "{fine}");
    }
}

#[test]
fn with_the_new_classifier_formatters_and_tree_moving_git_are_held_and_running_is_not() {
    for held in [
        "npx prettier --write",
        "npx eslint --fix .",
        "cargo fmt",
        "git pull",
        "git merge main",
        "git reset --hard HEAD~1",
        "git rebase main",
    ] {
        assert!(ran(held).is_err(), "{held}");
    }
    for fine in [
        "npx prettier --check .",
        "npx prettier --write src/main/Order.ts",
        "git reset",
        "git status",
    ] {
        assert_eq!(ran(fine), Ok(()), "{fine}");
    }
}

#[test]
fn without_a_list_every_command_is_free() {
    let tree = tree();
    let free = attempt(
        "Bash",
        r#"{"command":"git apply fix.patch"}"#,
        &[tree.as_str()],
    );
    assert!(check(&free.get()).is_ok());
}

#[test]
fn the_hook_blocks_a_frozen_edit_before_the_gate_and_lets_the_rest_through() {
    let tree = tree();
    let (path, text) = list();
    let held = edit(&[&format!("{tree}/src/test/OrderIT.java")]).with_file(&path, &text);
    let rig = testkit::Rig::new();
    let ctx = rig.ctx();
    let metadata = std::sync::Mutex::new(Value::Null);
    let hooked = sdk::HookCtx {
        session: "s",
        metadata: &metadata,
        turn: sdk::hook::TurnRef::default(),
        thread: "main",
        main: true,
        by: sdk::hook::By::Agent("main"),
        root: "/work/app",
        tools: &ctx,
        core: &Apart,
        span: sdk::hook::SpanRef::default(),
    };
    let attempt = held.get();
    let event = Event::PreToolUse {
        attempt: &attempt,
        past: &[],
    };
    let answer = Frozen::default().run(&hooked, &event).unwrap();
    assert!(answer.block.unwrap().contains("is frozen"));
    assert_eq!(Frozen::default().event(), "PreToolUse");
    let other = Frozen::default().run(&hooked, &Event::SessionEnd).unwrap();
    assert_eq!(other, sdk::HookResult::default());
}

struct Apart;

impl sdk::hook::Core for Apart {
    fn messages(&self) -> Vec<sdk::Message> {
        Vec::new()
    }

    fn skills(&self) -> Vec<String> {
        Vec::new()
    }

    fn llm(&self, _request: sdk::hook::Llm) -> Result<String, String> {
        Err("apart".to_string())
    }

    fn tool(&self, _name: &str, _args: &Value) -> Result<String, String> {
        Err("apart".to_string())
    }

    fn fire(&self, _event: &Event) -> sdk::HookResult {
        sdk::HookResult::default()
    }
}

fn hooked<'a>(
    ctx: &'a sdk::ToolCtx<'a>,
    metadata: &'a std::sync::Mutex<Value>,
) -> sdk::HookCtx<'a> {
    sdk::HookCtx {
        session: "s",
        metadata,
        turn: sdk::hook::TurnRef::default(),
        thread: "main",
        main: true,
        by: sdk::hook::By::Agent("main"),
        root: "/work/app",
        tools: ctx,
        core: &Apart,
        span: sdk::hook::SpanRef::default(),
    }
}

struct Bench {
    rig: testkit::Rig,
    hooks: Vec<std::sync::Arc<dyn Hook>>,
    test: String,
}

fn bench() -> Bench {
    let tree = tree();
    let (path, text) = list();
    let test = format!("{tree}/src/test/OrderIT.java");
    let rig = testkit::Rig::new()
        .with_file(&path, &text)
        .with_file(&test, "class OrderIT {}")
        .with_file(&format!("{tree}/cypress/e2e/orders/new.cy.ts"), "it()");
    Bench {
        rig,
        hooks: super::hooks(),
        test,
    }
}

impl Bench {
    fn fired(&self, hook: usize, event: &Event) -> sdk::HookResult {
        let ctx = self.rig.ctx();
        let metadata = std::sync::Mutex::new(Value::Null);
        self.hooks[hook]
            .run(&hooked(&ctx, &metadata), event)
            .unwrap()
    }

    fn before(&self, command: &str) -> sdk::HookResult {
        let args = Value::Object(vec![(
            "command".to_string(),
            Value::String(command.to_string()),
        )]);
        let paths = vec![tree()];
        let attempt = Attempt {
            tool: "Bash",
            args: &args,
            read_only: false,
            edits: false,
            paths: &paths,
            root: "/work/app",
            files: &self.rig.files,
            skill: None,
        };
        let event = Event::PreToolUse {
            attempt: &attempt,
            past: &[],
        };
        self.fired(0, &event)
    }

    fn after(&self) -> sdk::HookResult {
        let past = sdk::Past {
            tool: "Bash".to_string(),
            args: "{}".to_string(),
            ok: true,
        };
        let event = Event::PostToolUse {
            past: &past,
            text: "done",
        };
        self.fired(1, &event)
    }

    fn write(&self, path: &str, text: &str) {
        sdk::ports::Files::write(&self.rig.files, path, text).unwrap();
    }
}

const RESTORE: &str = "git checkout HEAD -- src/test/OrderIT.java";

fn restoring(answer: &sdk::HookResult) -> String {
    let [sdk::hook::Work::Tool { tool, args }] = answer.run.as_slice() else {
        panic!("expected one tool call, got {:?}", answer.run);
    };
    assert_eq!(tool, "Bash");
    args.get("command")
        .and_then(Value::as_str)
        .unwrap()
        .to_string()
}

#[test]
fn a_command_that_changed_a_frozen_test_has_the_program_restore_it_and_tells_both() {
    let bench = bench();
    assert_eq!(bench.before("make fmt"), sdk::HookResult::default());
    assert_eq!(bench.after(), sdk::HookResult::default());
    assert_eq!(bench.before("python3 fix.py"), sdk::HookResult::default());
    bench.write(&bench.test, "class OrderIT { /* weakened */ }");
    let told = bench.after();
    let command = restoring(&told);
    assert_eq!(
        command,
        format!(
            "git -C '{}' --literal-pathspecs checkout -- 'src/test/OrderIT.java'",
            tree()
        )
    );
    let (context, show) = (told.context.unwrap(), told.show.unwrap());
    assert!(context.starts_with("STOP.") && context.contains(&bench.test));
    assert!(context.contains(&command) && context.contains("git checkout HEAD -- <path>"));
    assert!(show.contains(&bench.test) && show.contains("restored from git now"));
    assert_eq!(told.block, None);
    assert_eq!(bench.after(), sdk::HookResult::default());
}

#[test]
fn the_restore_the_hook_asks_for_passes_the_frozen_guard_and_is_said_at_the_next_command() {
    let bench = bench();
    bench.before("python3 fix.py");
    bench.write(&bench.test, "weakened");
    let command = restoring(&bench.after());
    assert_eq!(bench.before(&command).block, None);
    bench.write(&bench.test, "class OrderIT {}");
    assert_eq!(bench.before("make test"), sdk::HookResult::default());
    let restored = bench.after();
    assert!(restored.context.unwrap().starts_with("Restored as frozen"));
    assert!(restored.show.unwrap().contains("back as they were"));
    assert_eq!(restored.run, Vec::new());
    assert!(bench.before(&command).block.is_some());
}

#[test]
fn a_restore_heard_by_the_hook_itself_is_a_restore_and_asks_for_no_more() {
    let bench = bench();
    bench.before("python3 fix.py");
    bench.write(&bench.test, "weakened");
    let command = restoring(&bench.after());
    assert_eq!(bench.before(&command).block, None);
    let failed = bench.after();
    assert!(failed.context.unwrap().starts_with("STOP."));
    assert_eq!(failed.run, Vec::new());
    assert_eq!(bench.before(&command).block, None);
    bench.write(&bench.test, "class OrderIT {}");
    let restored = bench.after();
    assert!(restored.context.unwrap().starts_with("Restored as frozen"));
    assert_eq!(restored.run, Vec::new());
}

#[test]
fn a_restore_that_did_not_happen_is_told_once_at_the_next_command_and_not_asked_again() {
    let bench = bench();
    bench.before("python3 fix.py");
    bench.write(&bench.test, "weakened");
    assert_eq!(bench.after().run.len(), 1);
    bench.before("make test");
    let still = bench.after();
    let (context, show) = (still.context.unwrap(), still.show.unwrap());
    assert!(context.starts_with("STOP.") && context.contains("Before anything else"));
    assert!(show.contains("The agent was told to restore them"));
    assert_eq!(still.run, Vec::new());
    bench.before("make test");
    assert_eq!(bench.after(), sdk::HookResult::default());
}

#[test]
fn a_file_removed_from_a_frozen_folder_is_restored_and_a_rewritten_list_is_left_to_be_told() {
    let bench = bench();
    let gone = format!("{}/cypress/e2e/orders/new.cy.ts", tree());
    bench.before("npm run clean");
    sdk::ports::Files::remove(&bench.rig.files, &gone).unwrap();
    bench.write(&list().0, "");
    let told = bench.after();
    let command = restoring(&told);
    assert!(command.ends_with("checkout -- 'cypress/e2e/orders/new.cy.ts'"));
    assert!(!command.contains(".frozen"));
    let context = told.context.unwrap();
    assert!(context.contains(&gone));
    assert!(context.contains(&format!("Git cannot put back {} that way", list().0)));
}

fn judged_by_the_program(command: &str, folder: &str) -> Option<String> {
    let bench = bench();
    let config = Value::Object(Vec::new());
    let guards = builtin::hooks::guardrails::all(
        vec!["/work/app".to_string()],
        &config,
        "/home/dev",
        "/home/dev/.store",
    );
    let args = Value::Object(vec![(
        "command".to_string(),
        Value::String(command.to_string()),
    )]);
    let paths = vec![folder.to_string()];
    let attempt = Attempt {
        tool: "Bash",
        args: &args,
        read_only: false,
        edits: false,
        paths: &paths,
        root: "/work/app",
        files: &bench.rig.files,
        skill: None,
    };
    let event = Event::PreToolUse {
        attempt: &attempt,
        past: &[],
    };
    let ctx = bench.rig.ctx();
    let metadata = std::sync::Mutex::new(Value::Null);
    let hooked = hooked(&ctx, &metadata);
    let heard = guards
        .hooks
        .iter()
        .filter(|hook| hook.event() == "PreToolUse");
    let mut answers = heard.map(|hook| hook.run(&hooked, &event).unwrap());
    answers.find_map(|answer| answer.block.or(answer.confirm))
}

#[test]
fn the_restore_passes_the_programs_guardrails_where_the_program_runs_it() {
    let test = vec![format!("{}/src/test/OrderIT.java", tree())];
    let main = super::restore::of(&test, true).unwrap().command;
    assert_eq!(judged_by_the_program(&main, &tree()), None);
    assert_eq!(
        judged_by_the_program(&main, &format!("{}/src", tree())),
        None
    );
    let helper = super::restore::of(&test, false).unwrap().command;
    assert_eq!(judged_by_the_program(&helper, &tree()), None);
    let refused = judged_by_the_program(&main, "/work/app").unwrap();
    assert!(refused.contains("is a main checkout"), "{refused}");
}

#[test]
fn only_a_changed_frozen_test_may_be_restored_and_the_restoring_is_checked() {
    let bench = bench();
    assert!(bench.before(RESTORE).block.is_some());
    bench.before("make fmt");
    bench.write(&bench.test, "changed");
    assert!(bench.after().context.is_some());
    for wider in [
        "git checkout HEAD -- .",
        "git checkout HEAD -- src/test/OrderIT.java; rm -rf src",
        "git checkout HEAD -- src/test/OrderIT.java cypress/e2e/orders/new.cy.ts",
        "git stash",
    ] {
        assert!(bench.before(wider).block.is_some(), "{wider}");
    }
    assert_eq!(bench.before(RESTORE).block, None);
    let still = bench.after();
    assert!(still.context.unwrap().starts_with("STOP."));
    assert!(still.show.is_some());
    let inside = format!("git -C {} restore -- src/test/OrderIT.java", tree());
    assert_eq!(bench.before(&inside).block, None);
    bench.write(&bench.test, "class OrderIT {}");
    let restored = bench.after();
    assert!(restored.context.unwrap().starts_with("Restored as frozen"));
    assert!(restored.show.unwrap().contains("back as they were"));
    assert!(bench.before(RESTORE).block.is_some());
}

#[test]
fn what_a_person_changes_between_two_commands_is_not_laid_on_the_command() {
    let bench = bench();
    bench.before("make test");
    assert_eq!(bench.after(), sdk::HookResult::default());
    bench.write(&bench.test, "class OrderIT { /* the person's fix */ }");
    bench.before("make test");
    assert_eq!(bench.after(), sdk::HookResult::default());
    assert!(bench.before(RESTORE).block.is_some());
}

#[test]
fn the_two_hooks_are_named_apart_and_listen_before_and_after_a_tool() {
    let hooks = super::hooks();
    let named: Vec<(&str, &str)> = hooks
        .iter()
        .map(|hook| (hook.name(), hook.event()))
        .collect();
    assert_eq!(
        named,
        [("frozen", "PreToolUse"), ("frozen_changed", "PostToolUse")]
    );
}
