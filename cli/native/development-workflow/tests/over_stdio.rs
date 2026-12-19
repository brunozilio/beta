use json::Value;
use plugin::host::{Opened, open};
use sdk::hook::{By, Core, Event, Hook, HookCtx, HookResult, Llm, SpanRef, TurnRef, Work};
use sdk::ports::Files;
use sdk::{Attempt, Message, Past, Tool};
use signing::{Signer, Signing};
use std::path::Path;
use std::sync::Mutex;

fn started() -> Result<Opened, String> {
    let manifest = plugin::manifest::read(include_str!("../plugin.toml"))?;
    let program = Path::new(env!("CARGO_BIN_EXE_development-workflow"));
    let folder = program.parent().ok_or("the test program has no folder")?;
    let started = local::plugin::start(folder, &manifest.command)?;
    open(manifest, started.output, Box::new(started.input))
}

struct Apart;

impl Core for Apart {
    fn messages(&self) -> Vec<Message> {
        Vec::new()
    }

    fn skills(&self) -> Vec<String> {
        Vec::new()
    }

    fn llm(&self, _request: Llm) -> Result<String, String> {
        Err("apart".to_string())
    }

    fn tool(&self, _name: &str, _args: &Value) -> Result<String, String> {
        Err("apart".to_string())
    }

    fn fire(&self, _event: &Event) -> HookResult {
        HookResult::default()
    }
}

fn hooked<'a>(ctx: &'a sdk::ToolCtx<'a>, metadata: &'a Mutex<Value>) -> HookCtx<'a> {
    HookCtx {
        session: "s",
        metadata,
        turn: TurnRef::default(),
        thread: "main",
        main: true,
        by: By::Agent("main"),
        root: "/work",
        tools: ctx,
        core: &Apart,
        span: SpanRef::default(),
    }
}

#[test]
fn the_program_started_as_a_plugin_offers_what_the_library_offers_and_signs_alike() {
    let opened = started().unwrap();
    let offer = development_workflow::offer().unwrap();
    assert_eq!(opened.connectors, offer.connectors);
    assert_eq!(opened.watches, offer.watches);
    assert_eq!(opened.words, offer.words);
    assert_eq!(opened.skills, offer.skills);
    assert_eq!(opened.agents, offer.agents);
    assert!(opened.providers.is_empty() && opened.tiers.is_empty());
    let key = format!("vera01es-{}", "0123456789abcdef".repeat(8));
    let signing = Signing {
        method: "GET",
        url: "https://api.veracode.com/appsec/v1/applications?page=0&size=1",
        user: "vera01ei-00112233445566778899aabbccddeeff",
        secret: &key,
        now_ms: 1_700_000_000_123,
        nonce: "000102030405060708090a0b0c0d0e0f",
    };
    let remote = &opened.signers[0];
    assert_eq!(remote.scheme(), "veracode");
    assert_eq!(
        remote.sign(&signing),
        development_workflow::Veracode.sign(&signing)
    );
    let bad = Signing {
        secret: "bad",
        ..signing
    };
    assert!(remote.sign(&bad).is_err());
}

#[test]
fn the_manifest_names_the_program_cargo_builds() {
    let manifest = plugin::manifest::read(include_str!("../plugin.toml")).unwrap();
    assert_eq!(manifest.name, "development-workflow");
    assert_eq!(manifest.command, env!("CARGO_PKG_NAME"));
}

#[test]
fn the_program_started_as_a_plugin_lends_its_tools_its_frozen_hook_and_the_review_model() {
    let opened = started().unwrap();
    let tools: Vec<&str> = opened.tools.iter().map(|tool| tool.name()).collect();
    assert_eq!(tools, ["ServiceMap", "Present"]);
    assert_eq!(opened.tools[1].skill(), Some("init"));
    assert_eq!(opened.models[0].name, development_workflow::REVIEW);
    let heard: Vec<&str> = opened.hooks.iter().map(|hook| hook.event()).collect();
    assert_eq!(heard, ["PreToolUse", "PostToolUse"]);
    let frozen = toolbox::brand::fill("/work/{folder}/worktrees/T-1");
    let rig = testkit::Rig::new()
        .with_file(&format!("{frozen}.frozen"), "src/OrderIT.java\n")
        .with_file("/work/src/lib.rs", "pub fn one() {}\n");
    let ctx = rig.ctx();
    let metadata = Mutex::new(Value::Null);
    let hooked = hooked(&ctx, &metadata);
    let args = Value::Null;
    let edit = |path: String| {
        let paths = vec![path];
        let attempt = Attempt {
            tool: "Edit",
            args: &args,
            read_only: false,
            edits: true,
            paths: &paths,
            root: "/work",
            files: &rig.files,
            skill: None,
        };
        let event = Event::PreToolUse {
            attempt: &attempt,
            past: &[],
        };
        opened.hooks[0].run(&hooked, &event).unwrap()
    };
    let held = edit(format!("{frozen}/src/OrderIT.java"));
    assert!(held.block.unwrap().contains("is frozen"));
    assert_eq!(
        edit(format!("{frozen}/src/Order.java")),
        HookResult::default()
    );
    let mapped = opened.tools[0]
        .run(&ctx, &Value::Object(Vec::new()))
        .unwrap();
    assert!(!mapped.is_empty());
}

fn said_in_every_language(opened: &Opened, show: &str) -> Result<Vec<String>, String> {
    for (language, text) in &opened.words {
        words::add(language, text)?;
    }
    let each = opened.words.iter().map(|(language, _)| {
        words::choose(language);
        words::translate(show)
    });
    let said = each.collect();
    words::choose("english");
    Ok(said)
}

#[test]
fn a_changed_frozen_test_reaches_the_program_as_a_restore_to_run_and_a_note_it_translates() {
    let opened = started().unwrap();
    let tree = toolbox::brand::fill("/work/{folder}/worktrees/T-1");
    let test = format!("{tree}/src/OrderIT.java");
    let rig = testkit::Rig::new()
        .with_file(&format!("{tree}.frozen"), "src/OrderIT.java\n")
        .with_file(&test, "class OrderIT {}");
    let ctx = rig.ctx();
    let metadata = Mutex::new(Value::Null);
    let hooked = hooked(&ctx, &metadata);
    let args = json::parse(r#"{"command":"python3 fix.py"}"#).unwrap();
    let paths = vec![tree.clone()];
    let attempt = Attempt {
        tool: "Bash",
        args: &args,
        read_only: false,
        edits: false,
        paths: &paths,
        root: "/work",
        files: &rig.files,
        skill: None,
    };
    let before = Event::PreToolUse {
        attempt: &attempt,
        past: &[],
    };
    assert_eq!(
        opened.hooks[0].run(&hooked, &before).unwrap(),
        HookResult::default()
    );
    rig.files
        .write(&test, "class OrderIT { /* weakened */ }")
        .unwrap();
    let past = Past {
        tool: "Bash".to_string(),
        args: args.to_json(),
        ok: true,
    };
    let after = Event::PostToolUse {
        past: &past,
        text: "done",
    };
    let answer = opened.hooks[1].run(&hooked, &after).unwrap();
    let [Work::Tool { tool, args }] = answer.run.as_slice() else {
        panic!("expected one tool call, got {:?}", answer.run);
    };
    assert_eq!(tool, "Bash");
    assert_eq!(
        args.get("command").and_then(Value::as_str),
        Some(
            format!("git -C '{tree}' --literal-pathspecs checkout -- 'src/OrderIT.java'").as_str()
        )
    );
    let show = answer.show.unwrap();
    let said = said_in_every_language(&opened, &show).unwrap();
    assert_eq!(said.len(), 5);
    for each in said {
        assert!(each != show && each.contains(&test), "{each}");
    }
}
