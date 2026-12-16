use super::Apart;
use crate::guest::{Guest, Offer};
use crate::host::{Opened, open};
use crate::manifest::Manifest;
use crate::model::Model;
use crate::peer::Peer;
use json::Value;
use json::schema::{Schema, required};
use sdk::hook::{By, Event, Hook, HookCtx, HookResult, SpanRef, TurnRef, Work};
use sdk::{Attempt, Past, Question, Tool, ToolCtx};
use std::io::pipe;
use std::sync::{Arc, Mutex};
use testkit::Rig;

struct Peek;

impl Tool for Peek {
    fn name(&self) -> &'static str {
        "Peek"
    }

    fn description(&self) -> &'static str {
        "Reads a file and asks the person about it"
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![required("path", Schema::String, "The file")])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn skill(&self) -> Option<&'static str> {
        Some("init")
    }

    fn run(&self, ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        let path = sdk::tool::text(args, "path")?;
        let text = ctx.files.read(path)?;
        let choices = [("Yes".to_string(), String::new())];
        let asked = [Question {
            header: path,
            text: &text,
            choices: &choices,
            multi: false,
        }];
        let picked = ctx.front.ask(&asked).unwrap_or_default();
        let said = picked.first().and_then(|each| each.first()).cloned();
        if args.get("write").is_some() {
            ctx.files.write(path, "changed")?;
        }
        Ok(format!("{text} {}", said.unwrap_or_default()))
    }
}

struct Frozen;

impl Hook for Frozen {
    fn name(&self) -> &str {
        "frozen"
    }

    fn event(&self) -> &str {
        "PreToolUse"
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let Event::PreToolUse { attempt, .. } = event else {
            return Ok(HookResult::default());
        };
        let list = attempt.files.read(&format!("{}/.frozen", attempt.root))?;
        let held = attempt
            .paths
            .iter()
            .find(|path| list.lines().any(|line| line == *path));
        Ok(match held {
            Some(path) => HookResult::block(format!("{path} is frozen")),
            None => HookResult::context(format!("{} may change", attempt.tool)),
        })
    }
}

struct Restoring;

fn restore() -> Work {
    Work::Tool {
        tool: "Bash".into(),
        args: testkit::args(r#"{"command":"git checkout -- test.rs"}"#),
    }
}

impl Hook for Restoring {
    fn name(&self) -> &str {
        "restoring"
    }

    fn event(&self) -> &str {
        "PostToolUse"
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let Event::PostToolUse { past, text } = event else {
            return Ok(HookResult::default());
        };
        let run = match (past.tool.as_str(), *text) {
            ("Bash", "agent") => vec![Work::Agent {
                agent: "explore".into(),
                prompt: "look".into(),
            }],
            ("Bash", _) => vec![restore(), Work::Message("test.rs changed".into())],
            _ => Vec::new(),
        };
        Ok(HookResult {
            show: Some("seen".into()),
            run,
            ..HookResult::default()
        })
    }
}

fn opened() -> (Opened, Arc<Peer>) {
    let (host_reads, guest_writes) = pipe().unwrap();
    let (guest_reads, host_writes) = pipe().unwrap();
    let offer = Offer {
        tools: vec![Arc::new(Peek)],
        hooks: vec![Arc::new(Frozen), Arc::new(Restoring)],
        models: vec![Model::new("review", "the reviewers")],
        ..Offer::default()
    };
    let peer = Peer::start(
        crate::host::guest(),
        Box::new(guest_reads),
        Box::new(guest_writes),
        Arc::new(Guest::new(offer)),
    );
    let manifest = Manifest {
        name: "flow".into(),
        version: "1.0.0".into(),
        description: String::new(),
        command: "flow".into(),
        page: None,
    };
    let opened = open(manifest, Box::new(host_reads), Box::new(host_writes)).unwrap();
    (opened, peer)
}

fn hooked<'a>(ctx: &'a ToolCtx<'a>, metadata: &'a Mutex<Value>) -> HookCtx<'a> {
    HookCtx {
        session: "s1",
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
fn a_plugin_declares_its_tools_hooks_and_model_roles() {
    let (opened, _peer) = opened();
    let tool = &opened.tools[0];
    assert_eq!(tool.name(), "Peek");
    assert!(tool.read_only());
    assert_eq!(tool.skill(), Some("init"));
    assert_eq!(opened.hooks[0].event(), "PreToolUse");
    assert_eq!(opened.models, vec![Model::new("review", "the reviewers")]);
}

#[test]
fn a_plugin_tool_reads_files_and_asks_the_person_through_the_program() {
    let (opened, _peer) = opened();
    let rig = Rig::new()
        .with_file("/work/notes.md", "hello")
        .person_answers(Some(vec![vec!["Yes".into()]]));
    let ran = opened.tools[0].run(&rig.ctx(), &testkit::args(r#"{"path":"/work/notes.md"}"#));
    assert_eq!(ran.unwrap(), "hello Yes");
}

#[test]
fn a_plugin_tool_never_writes_through_the_program() {
    let (opened, _peer) = opened();
    let rig = Rig::new().with_file("/work/notes.md", "hello");
    let args = testkit::args(r#"{"path":"/work/notes.md","write":true}"#);
    let refused = opened.tools[0].run(&rig.ctx(), &args).unwrap_err();
    assert!(refused.contains("never writes"), "{refused}");
    assert_eq!(rig.content("/work/notes.md"), "hello");
}

#[test]
fn a_plugin_tool_never_reads_outside_the_workspace() {
    let (opened, _peer) = opened();
    let rig = Rig::new().with_file("/etc/passwd", "root");
    for path in ["/etc/passwd", "/work/../etc/passwd", "notes.md"] {
        let args = Value::Object(vec![("path".into(), Value::String(path.into()))]);
        let refused = opened.tools[0].run(&rig.ctx(), &args).unwrap_err();
        assert!(refused.contains("outside /work"), "{path}: {refused}");
    }
}

#[test]
fn a_plugin_hook_blocks_a_call_from_what_it_reads_in_the_workspace() {
    let (opened, _peer) = opened();
    let rig = Rig::new().with_file("/work/.frozen", "/work/test.rs\n");
    let ctx = rig.ctx();
    let metadata = Mutex::new(Value::Null);
    let args = testkit::args("{}");
    let run = |path: &str| {
        let paths = vec![path.to_string()];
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
        opened.hooks[0]
            .run(&hooked(&ctx, &metadata), &event)
            .unwrap()
    };
    assert_eq!(
        run("/work/test.rs").block.as_deref(),
        Some("/work/test.rs is frozen")
    );
    assert_eq!(
        run("/work/main.rs").context.as_deref(),
        Some("Edit may change")
    );
}

#[test]
fn an_event_a_plugin_cannot_hear_is_not_sent() {
    let (opened, _peer) = opened();
    let rig = Rig::new();
    let ctx = rig.ctx();
    let metadata = Mutex::new(Value::Null);
    let event = Event::FolderAdded { folder: "/x" };
    let result = opened.hooks[0]
        .run(&hooked(&ctx, &metadata), &event)
        .unwrap();
    assert_eq!(result, HookResult::default());
}

fn after(opened: &Opened, tool: &str, text: &str) -> Result<HookResult, String> {
    let rig = Rig::new();
    let ctx = rig.ctx();
    let metadata = Mutex::new(Value::Null);
    let past = Past {
        tool: tool.into(),
        args: "{}".into(),
        ok: true,
    };
    let event = Event::PostToolUse { past: &past, text };
    opened.hooks[1].run(&hooked(&ctx, &metadata), &event)
}

#[test]
fn a_plugin_hook_hands_the_program_work_to_run() {
    let (opened, _peer) = opened();
    let answered = after(&opened, "Bash", "done").unwrap();
    assert_eq!(
        answered.run,
        vec![restore(), Work::Message("test.rs changed".into())]
    );
    assert_eq!(answered.show.as_deref(), Some("seen"));
    assert_eq!(after(&opened, "Read", "done").unwrap().run, Vec::new());
}

#[test]
fn a_plugin_hook_asking_for_an_agent_fails_instead_of_losing_the_work() {
    let (opened, _peer) = opened();
    let refused = after(&opened, "Bash", "agent").unwrap_err();
    assert!(refused.contains("cannot ask for an agent"), "{refused}");
}
