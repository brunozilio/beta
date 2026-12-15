use json::Value;
use plugin::host::{Opened, open};
use sdk::hook::{By, Core, Event, Hook, HookCtx, HookResult, Llm, SpanRef, TurnRef};
use sdk::{Attempt, Message, Tool};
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
    let hooked = HookCtx {
        session: "s",
        metadata: &metadata,
        turn: TurnRef::default(),
        thread: "main",
        main: true,
        by: By::Agent("main"),
        root: "/work",
        tools: &ctx,
        core: &Apart,
        span: SpanRef::default(),
    };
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
