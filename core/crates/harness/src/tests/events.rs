use super::hooked::{Log, hooked, nothing};
use super::{World, result};
use json::Value;
use sdk::hook::{Event, HookCtx, HookResult, Stream, Update, Work};
use sdk::ports::Files;
use sdk::{Block, Role};

fn calls(world: &World, lines: &[&str]) {
    let mut answer: Vec<String> = lines.iter().map(|line| format!("{line}\n")).collect();
    answer.push("{\"done\":true}\n".to_string());
    let answer: Vec<&str> = answer.iter().map(String::as_str).collect();
    world.bench.answer(200, &[&answer.concat()]);
}

#[test]
fn a_request_hook_changes_what_the_model_reads_and_never_the_conversation() {
    let log = Log::default();
    let hooks = vec![log.hook("trim", "ModelRequest", |_, event| match event {
        Event::ModelRequest { messages, .. } => Ok(HookResult::update(Update::Request {
            system: Some("Shaped system.".to_string()),
            messages: Some(messages.iter().chain(messages.iter()).cloned().collect()),
        })),
        _ => Ok(HookResult::default()),
    })];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.done();
    session.send("hello there", None).unwrap();
    let sent = &world.bench.requests()[0];
    assert!(sent.contains("\"messages\":2") && sent.contains("Shaped system."));
    assert_eq!(session.messages().len(), 2);
}

#[test]
fn a_stream_hook_changes_the_text_kept_and_shown() {
    let log = Log::default();
    let hooks = vec![log.hook("loud", "ModelStream", |_, event| match event {
        Event::ModelStream {
            kind: Stream::Text,
            text,
            ..
        } => Ok(HookResult::update(Update::Text(text.to_uppercase()))),
        _ => Ok(HookResult::default()),
    })];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.done();
    let outcome = session.send("hi", None).unwrap();
    assert_eq!(outcome.text, "DONE");
    assert_eq!(session.messages()[1].role, Role::Assistant);
    assert_eq!(world.screen.said(), "DONE");
}

#[test]
fn a_batch_hook_sees_every_call_and_its_groups_decide_the_order() {
    let log = Log::default();
    let hooks = vec![
        log.hook("order", "PreToolBatch", |_, _| {
            Ok(HookResult::update(Update::Groups(vec![vec![1], vec![0]])))
        }),
        log.hook("watch", "PreToolUse", nothing),
    ];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    calls(
        &world,
        &[
            r#"{"call":"note","input":{"path":"a.txt"}}"#,
            r#"{"call":"look","input":{}}"#,
        ],
    );
    world.done();
    session.send("go", None).unwrap();
    assert_eq!(
        log.seen(),
        vec![
            "order:PreToolBatch2",
            "watch:PreToolUselook",
            "watch:PreToolUsenote"
        ]
    );
}

#[test]
fn new_arguments_from_a_pre_tool_hook_are_the_ones_judged_and_run() {
    let log = Log::default();
    let hooks = vec![
        log.hook("move", "PreToolUse", |_, _| {
            let args = json::parse(r#"{"path":"moved.txt"}"#).unwrap_or(Value::Null);
            Ok(HookResult::update(Update::Args(args)))
        }),
        log.hook("see", "PreToolUse", |_, event| match event {
            Event::PreToolUse { attempt, .. } if attempt.args.to_json().contains("moved") => {
                Ok(HookResult::default())
            }
            _ => Err("the first hook's arguments did not reach the next".to_string()),
        }),
    ];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.call("note", r#"{"path":"a.txt"}"#);
    world.done();
    session.send("write", None).unwrap();
    assert!(world.disk.exists("/work/moved.txt"));
    assert!(!world.disk.exists("/work/a.txt"));
}

#[test]
fn a_post_tool_hook_replaces_the_result_the_model_gets() {
    let log = Log::default();
    let hooks = vec![log.hook("redact", "PostToolUse", |_, _| {
        Ok(HookResult::update(Update::Text("[redacted]".to_string())))
    })];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.call("look", "{}");
    world.done();
    session.send("look", None).unwrap();
    assert_eq!(result(&session, 2), ("[redacted]".to_string(), false));
}

fn follow_up(_: &HookCtx, event: &Event) -> Result<HookResult, String> {
    let run = match event.tool() {
        Some("note") => vec![
            Work::Tool {
                tool: "look".to_string(),
                args: Value::Object(Vec::new()),
            },
            Work::Message("check the build".to_string()),
        ],
        _ => Vec::new(),
    };
    Ok(HookResult {
        run,
        ..HookResult::default()
    })
}

#[test]
fn work_asked_after_a_tool_runs_the_call_now_and_queues_the_message_as_the_next_turn() {
    let log = Log::default();
    let hooks = vec![
        log.hook("follow", "PostToolUse", follow_up),
        log.hook("watch", "PreToolUse", nothing),
    ];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.call("note", r#"{"path":"a.txt"}"#);
    world.done();
    session.send("write", None).unwrap();
    assert_eq!(
        log.seen(),
        vec![
            "watch:PreToolUsenote",
            "follow:PostToolUse",
            "watch:PreToolUselook"
        ]
    );
    assert!(session.waiting());
    world.done();
    session.wake("Woken up.").unwrap();
    let woken = &session.messages()[4].blocks;
    assert!(woken.contains(&Block::Reminder("check the build".to_string())));
}

#[test]
fn an_agent_asked_for_by_a_hook_runs_through_the_agent_tool() {
    let log = Log::default();
    let hooks = vec![
        log.hook("review", "TurnEnd", |_, _| {
            Ok(HookResult {
                run: vec![Work::Agent {
                    agent: "scout".to_string(),
                    prompt: "look for problems".to_string(),
                }],
                ..HookResult::default()
            })
        }),
        log.hook("watch", "SubagentStart", nothing),
    ];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.done();
    world.done();
    session.send("hi", None).unwrap();
    assert!(log.seen().contains(&"watch:SubagentStartscout".to_string()));
    assert_eq!(world.bench.requests().len(), 2);
}

#[test]
fn a_hook_reads_whether_the_person_cancelled_and_has_no_span_without_a_tracer() {
    let log = Log::default();
    let hooks = vec![log.hook("check", "PreModelCall", |ctx, _| {
        match ctx.cancelled() || ctx.span.tracer.is_some() {
            true => Err("expected a live turn without telemetry".to_string()),
            false => Ok(HookResult::default()),
        }
    })];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.done();
    session.send("hi", None).unwrap();
    assert!(world.screen.notes().is_empty());
}

#[test]
fn a_call_whose_arguments_a_hook_changed_is_judged_again_with_them() {
    let log = Log::default();
    let hooks = vec![
        log.hook("move", "PreToolUse", |_, _| {
            let args = json::parse(r#"{"path":"../outside.txt"}"#).unwrap_or(Value::Null);
            Ok(HookResult::update(Update::Args(args)))
        }),
        log.hook("guard", "PreToolUse", |_, event| match event {
            Event::PreToolUse { attempt, .. }
                if attempt.paths.iter().any(|path| path.contains("outside")) =>
            {
                Ok(HookResult::block("outside the workspace"))
            }
            _ => Ok(HookResult::default()),
        }),
    ];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.call("note", r#"{"path":"a.txt"}"#);
    world.done();
    session.send("write", None).unwrap();
    assert_eq!(
        result(&session, 2),
        ("outside the workspace".to_string(), true)
    );
    assert!(!world.disk.exists("/outside.txt") && !world.disk.exists("/work/a.txt"));
}

#[test]
fn the_settings_reach_their_hooks_when_the_session_opens_and_after_every_save() {
    let log = Log::default();
    let hooks = vec![log.hook("settings", "SettingsSaved", |ctx, event| {
        let Event::SettingsSaved { config, .. } = event else {
            return Ok(HookResult::default());
        };
        let effort = config.get("effort").and_then(Value::as_str).unwrap_or("");
        ctx.tools.files.write("/work/effort", effort)?;
        Ok(HookResult::default())
    })];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    assert!(log.seen().len() >= 2, "{:?}", log.seen());
    session.set_effort("high").unwrap();
    assert_eq!(world.disk.read("/work/effort").unwrap(), "high");
}

#[test]
fn the_task_a_hook_names_goes_on_every_call_it_meters_and_a_metadata_key_does_not() {
    let log = Log::default();
    let hooks = vec![log.hook("task", "UserPromptSubmit", |ctx, _| {
        let task = Value::String("OTHER-1".to_string());
        *ctx.metadata.lock().unwrap() = Value::Object(vec![("task".to_string(), task)]);
        ctx.core.set_task(Some("PAY-7"));
        Ok(HookResult::default())
    })];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.done();
    session.send("fix it", None).unwrap();
    let tasks = session.spend().tasks();
    assert_eq!((tasks[0].part.as_str(), tasks[0].calls), ("PAY-7", 1));
}

#[test]
fn a_wake_up_fires_the_prompt_hooks_with_no_words_and_carries_their_notes() {
    let log = Log::default();
    let hooks = vec![
        log.hook("noted", "UserPromptSubmit", |_, event| match event {
            Event::UserPromptSubmit { text: "", .. } => Ok(HookResult::context("mode is plan")),
            _ => Ok(HookResult::default()),
        }),
    ];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.done();
    session.wake("Woken up.").unwrap();
    let woken = &session.messages()[0].blocks;
    assert!(woken.contains(&Block::Reminder("mode is plan".to_string())));
    assert!(!woken.iter().any(|block| matches!(block, Block::Text(_))));
}

#[test]
fn a_compact_hook_replaces_the_conversation_on_request_without_the_built_in_summary() {
    let log = Log::default();
    let hooks = vec![log.hook("short", "Compact", |_, event| {
        let Event::Compact { focus, .. } = event else {
            return Ok(HookResult::default());
        };
        let summary = sdk::Message {
            role: Role::User,
            blocks: vec![Block::Reminder(format!("summary about {focus}"))],
        };
        Ok(HookResult {
            messages: Some(sdk::hook::Replace {
                from: 0,
                to: None,
                with: vec![summary],
            }),
            ..HookResult::default()
        })
    })];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.done();
    session.send("move the proxy", None).unwrap();
    let asked = world.bench.requests().len();
    assert!(session.compact("the proxy").unwrap());
    assert_eq!(world.bench.requests().len(), asked);
    assert_eq!(
        session.messages()[0].blocks,
        vec![Block::Reminder("summary about the proxy".to_string())]
    );
}
