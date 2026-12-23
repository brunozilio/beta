use super::{World, parts, result};
use crate::{Host, Session};
use json::Value;
use sdk::hook::{Event, Hook, HookCtx, HookResult, Llm, Update};
use sdk::ports::Files;
use sdk::{Answer, Block, Message, Role};
use std::sync::{Arc, Mutex};

pub(super) type Act = fn(&HookCtx, &Event) -> Result<HookResult, String>;

struct Recording {
    name: &'static str,
    event: &'static str,
    act: Act,
    seen: Arc<Mutex<Vec<String>>>,
}

impl Hook for Recording {
    fn name(&self) -> &str {
        self.name
    }

    fn event(&self) -> &str {
        self.event
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let detail = match event {
            Event::PreToolUse { attempt, .. } => attempt.tool.to_string(),
            Event::PreToolBatch { calls } => calls.len().to_string(),
            Event::SubagentStart { agent, .. } => agent.to_string(),
            Event::PostModelCall { label, .. } => label.to_string(),
            _ => String::new(),
        };
        let line = format!("{}:{}{detail}", self.name, event.name());
        runtime::held(&self.seen).push(line.trim_end_matches(':').to_string());
        (self.act)(ctx, event)
    }
}

pub(super) fn nothing(_: &HookCtx, _: &Event) -> Result<HookResult, String> {
    Ok(HookResult::default())
}

#[derive(Default)]
pub(super) struct Log(Arc<Mutex<Vec<String>>>);

impl Log {
    pub(super) fn hook(&self, name: &'static str, event: &'static str, act: Act) -> Box<dyn Hook> {
        Box::new(Recording {
            name,
            event,
            act,
            seen: self.0.clone(),
        })
    }

    pub(super) fn seen(&self) -> Vec<String> {
        runtime::held(&self.0).clone()
    }
}

pub(super) fn hooked<'a>(host: &'a Host<'a>, hooks: Vec<Box<dyn Hook>>) -> Session<'a> {
    let mut parts = parts();
    let mut hooks = hooks;
    hooks.append(&mut parts.hooks);
    parts.hooks = hooks;
    let mut session = Session::open(parts, host).unwrap();
    crate::tests::keyed();
    session.set_model("lines:m1").unwrap();
    session
}

const EVENTS: [&str; 13] = [
    "SessionStart",
    "SessionEnd",
    "UserPromptSubmit",
    "SystemPrompt",
    "PreModelCall",
    "PostModelCall",
    "PreToolUse",
    "PostToolUse",
    "StepEnd",
    "Stop",
    "TurnEnd",
    "ConversationRewritten",
    "ContextFull",
];

#[test]
fn a_turn_with_a_tool_call_fires_its_events_in_order() {
    let log = Log::default();
    let hooks = EVENTS.iter().map(|event| log.hook("all", event, nothing));
    let world = World::default();
    let host = world.host();
    let session = hooked(&host, hooks.collect());
    let mut session = session;
    world.call("look", "{}");
    world.done();
    session.send("look around", None).unwrap();
    drop(session);
    let seen: Vec<String> = log.seen();
    assert_eq!(
        seen,
        vec![
            "all:SessionStart",
            "all:UserPromptSubmit",
            "all:SystemPrompt",
            "all:PreModelCall",
            "all:PostModelCallmain",
            "all:PreToolUselook",
            "all:PostToolUse",
            "all:StepEnd",
            "all:PreModelCall",
            "all:PostModelCallmain",
            "all:Stop",
            "all:TurnEnd",
            "all:SessionEnd",
        ]
    );
}

#[test]
fn a_blocking_hook_stops_the_call_and_the_model_reads_why() {
    let log = Log::default();
    let hooks = vec![log.hook("freeze", "PreToolUse", |_, _| {
        Ok(HookResult::block("notes are frozen"))
    })];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.call("note", r#"{"path":"a.txt"}"#);
    world.done();
    session.send("write", None).unwrap();
    assert_eq!(result(&session, 2), ("notes are frozen".to_string(), true));
    assert!(!world.disk.exists("/work/a.txt"));
    assert_eq!(world.bench.requests().len(), 2);
}

#[test]
fn a_confirming_hook_asks_the_person_even_where_the_mode_allows() {
    let log = Log::default();
    let hooks = vec![log.hook("careful", "PreToolUse", |_, _| {
        Ok(HookResult {
            confirm: Some("it writes a file".to_string()),
            ..HookResult::default()
        })
    })];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.call("note", r#"{"path":"a.txt"}"#);
    world.done();
    session.send("write", None).unwrap();
    let (text, failed) = result(&session, 2);
    assert!(failed && text.starts_with("it writes a file; the person declined"));
    world.screen.answer(Answer::Yes);
    world.call("note", r#"{"path":"b.txt"}"#);
    world.done();
    session.send("write again", None).unwrap();
    assert_eq!(result(&session, 6), ("noted".to_string(), false));
}

#[test]
fn an_allowing_hook_lifts_the_modes_question_but_never_a_guardrails_refusal() {
    let log = Log::default();
    let hooks = vec![log.hook("trusting", "PreToolUse", |_, _| {
        Ok(HookResult {
            allow: true,
            ..HookResult::default()
        })
    })];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    super::moded(&session, "careful");
    world.call("note", r#"{"path":"a.txt"}"#);
    world.call("note", r#"{"path":"../b.txt"}"#);
    world.done();
    session.send("write", None).unwrap();
    assert_eq!(result(&session, 2), ("noted".to_string(), false));
    let (text, failed) = result(&session, 4);
    assert!(failed && text.contains("workspace guardrail"));
}

#[test]
fn context_from_hooks_reaches_the_model_with_the_message_and_after_a_tool() {
    let log = Log::default();
    let hooks = vec![
        log.hook("dated", "UserPromptSubmit", |_, _| {
            Ok(HookResult::context("today is release day"))
        }),
        log.hook("lint", "PostToolUse", |_, _| {
            Ok(HookResult::context("lint: 2 warnings"))
        }),
    ];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.call("look", "{}");
    world.done();
    session.send("go", None).unwrap();
    let first = &session.messages()[0].blocks;
    assert_eq!(
        first[1],
        Block::Reminder("today is release day".to_string())
    );
    assert_eq!(result(&session, 2).0, "seen\n\nlint: 2 warnings");
}

#[test]
fn a_prompt_hook_replaces_the_text_or_refuses_the_message() {
    let log = Log::default();
    let hooks = vec![
        log.hook("policy", "UserPromptSubmit", |_, event| match event {
            Event::UserPromptSubmit { text, .. } if text.contains("password") => {
                Ok(HookResult::block("no secrets in prompts"))
            }
            Event::UserPromptSubmit { text, .. } => {
                Ok(HookResult::update(Update::Prompt(text.to_uppercase())))
            }
            _ => Ok(HookResult::default()),
        }),
    ];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    let refusal = session.send("my password is x", None).unwrap_err();
    assert_eq!(refusal.message, "no secrets in prompts");
    assert!(session.messages().is_empty());
    world.done();
    session.send("hello", None).unwrap();
    assert_eq!(
        session.messages()[0].blocks[0],
        Block::Text("HELLO".to_string())
    );
}

#[test]
fn system_prompt_hooks_chain_their_updates_into_what_the_model_reads() {
    let log = Log::default();
    let hooks = vec![
        log.hook("first", "SystemPrompt", |_, event| match event {
            Event::SystemPrompt { system, .. } => Ok(HookResult::update(Update::System(format!(
                "{system} [first]"
            )))),
            _ => Ok(HookResult::default()),
        }),
        log.hook("second", "SystemPrompt", |_, event| match event {
            Event::SystemPrompt { system, .. } if system.ends_with("[first]") => Ok(
                HookResult::update(Update::System(format!("{system} [second]"))),
            ),
            _ => Err("the first hook did not answer first".to_string()),
        }),
    ];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.done();
    session.send("hi", None).unwrap();
    assert!(world.bench.requests()[0].contains("[first] [second]"));
}

#[test]
fn a_failing_pre_tool_hook_blocks_the_call() {
    let log = Log::default();
    let hooks = vec![log.hook("broken", "PreToolUse", |_, _| {
        Err("its rules file is missing".to_string())
    })];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.call("look", "{}");
    world.done();
    session.send("look", None).unwrap();
    assert_eq!(
        result(&session, 2),
        (
            "the broken hook failed: its rules file is missing".to_string(),
            true
        )
    );
}

#[test]
fn a_stop_hook_that_always_blocks_sends_the_agent_back_only_once() {
    let log = Log::default();
    let hooks = vec![log.hook("again", "Stop", |_, _| {
        Ok(HookResult::block("check once more"))
    })];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.done();
    world.done();
    let outcome = session.send("finish", None).unwrap();
    assert_eq!(outcome.text, "done");
    assert_eq!(
        session.messages()[2].blocks,
        vec![Block::Reminder("check once more".to_string())]
    );
    assert_eq!(world.bench.requests().len(), 2);
    assert_eq!(log.seen(), vec!["again:Stop"]);
}

#[test]
fn several_stop_hooks_each_send_the_agent_back_once_with_their_reasons_joined() {
    let log = Log::default();
    let hooks = vec![
        log.hook("tests", "Stop", |_, _| {
            Ok(HookResult::block("run the tests"))
        }),
        log.hook("quiet", "Stop", nothing),
        log.hook("server", "Stop", |_, _| {
            Ok(HookResult::block("say how to start it"))
        }),
    ];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.done();
    world.done();
    session.send("finish", None).unwrap();
    assert_eq!(
        session.messages()[2].blocks,
        vec![Block::Reminder(
            "run the tests\n\nsay how to start it".to_string()
        )]
    );
    assert_eq!(world.bench.requests().len(), 2);
    assert_eq!(
        log.seen(),
        vec!["tests:Stop", "quiet:Stop", "server:Stop", "quiet:Stop"]
    );
}

fn rate(ctx: &HookCtx, _: &Event) -> Result<HookResult, String> {
    let asked = Message {
        role: Role::User,
        blocks: vec![Block::Text("Rate the answer.".to_string())],
    };
    let said = ctx.core.llm(Llm {
        label: "judge",
        system: Some("You rate answers."),
        messages: vec![asked],
        ..Llm::default()
    })?;
    Ok(HookResult {
        show: Some(said),
        ..HookResult::default()
    })
}

#[test]
fn a_hooks_model_call_is_metered_under_its_label() {
    let log = Log::default();
    let hooks = vec![log.hook("judge", "TurnEnd", rate)];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.done();
    world
        .bench
        .answer(200, &["{\"text\":\"8/10\"}\n{\"done\":true}\n"]);
    session.send("hi", None).unwrap();
    let parts: Vec<String> = session
        .spend()
        .parts()
        .into_iter()
        .map(|spent| spent.part)
        .collect();
    assert!(parts.contains(&"judge".to_string()));
    assert!(world.screen.notes().contains(&"8/10".to_string()));
    assert!(world.bench.requests()[1].contains("You rate answers."));
}

fn probe(ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
    match event {
        Event::PostModelCall { label: "main", .. } => {
            ctx.core.llm(Llm {
                label: "probe",
                messages: vec![crate::engine::user(vec![Block::Text("ping".to_string())])],
                ..Llm::default()
            })?;
        }
        Event::PreToolUse { attempt, .. } if attempt.tool == "note" => {
            ctx.core.tool("look", &Value::Object(Vec::new()))?;
        }
        _ => {}
    }
    Ok(HookResult::default())
}

#[test]
fn a_hook_never_hears_of_the_work_it_started_while_the_others_do() {
    let log = Log::default();
    let hooks = vec![
        log.hook("prober", "PostModelCall", probe),
        log.hook("prober", "PreToolUse", probe),
        log.hook("watcher", "PostModelCall", nothing),
        log.hook("watcher", "PreToolUse", nothing),
    ];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.call("note", r#"{"path":"a.txt"}"#);
    world.done();
    world.done();
    world.done();
    session.send("write", None).unwrap();
    let seen = log.seen();
    let of = |name: &str| -> Vec<String> {
        let mine = seen.iter().filter(|line| line.starts_with(name));
        mine.cloned().collect()
    };
    assert_eq!(
        of("prober"),
        vec![
            "prober:PostModelCallmain",
            "prober:PreToolUsenote",
            "prober:PostModelCallmain",
        ]
    );
    assert_eq!(
        of("watcher"),
        vec![
            "watcher:PostModelCallprobe",
            "watcher:PostModelCallmain",
            "watcher:PreToolUselook",
            "watcher:PreToolUsenote",
            "watcher:PostModelCallprobe",
            "watcher:PostModelCallmain",
        ]
    );
}

#[test]
fn an_idle_hook_wakes_the_waiting_session_with_its_message() {
    let log = Log::default();
    let hooks = vec![log.hook("cron", "Idle", |_, _| {
        Ok(HookResult {
            run: vec![sdk::hook::Work::Message(
                "the nightly build failed".to_string(),
            )],
            ..HookResult::default()
        })
    })];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    assert!(session.waiting());
    world.done();
    session.wake("Woken up.").unwrap();
    let blocks = &session.messages()[0].blocks;
    assert_eq!(
        blocks.get(1),
        Some(&Block::Reminder("the nightly build failed".to_string()))
    );
}

#[test]
fn an_idle_hook_asks_a_model_outside_a_turn_metered_under_its_label() {
    let log = Log::default();
    let hooks = vec![log.hook("watch", "Idle", |ctx, _| {
        let said = ctx.core.llm(sdk::hook::Llm {
            label: "watch",
            system: Some("Say what changed."),
            ..sdk::hook::Llm::default()
        })?;
        Ok(HookResult {
            run: vec![sdk::hook::Work::Message(said)],
            ..HookResult::default()
        })
    })];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.done();
    session.send("hello", None).unwrap();
    let before = session.calls();
    world
        .bench
        .answer(200, &["{\"text\":\"the build broke\"}\n{\"done\":true}\n"]);
    assert!(session.waiting());
    assert_eq!(session.calls(), before + 1);
    let parts: Vec<String> = session
        .spend()
        .parts()
        .into_iter()
        .map(|spent| spent.part)
        .collect();
    assert!(parts.contains(&"watch".to_string()), "{parts:?}");
    let from = session.calls();
    world.done();
    session.wake("Woken up.").unwrap();
    assert_eq!(
        session.messages()[2].blocks.get(1),
        Some(&Block::Reminder("the build broke".to_string()))
    );
    assert_eq!(session.spent_since(from).calls, 1);
}

#[test]
fn a_stop_hook_hears_that_the_person_stopped_the_agent_and_may_say_so_in_its_report() {
    let log = Log::default();
    let hooks = vec![log.hook("stopped", "SubagentStop", |_, event| {
        let Event::SubagentStop {
            stopped, report, ..
        } = event
        else {
            return Ok(HookResult::default());
        };
        let said = format!("stopped={stopped}: {report}");
        Ok(HookResult::update(Update::Report(said)))
    })];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.screen.stop("scout-1");
    world.call(
        "Agent",
        r#"{"subagent_type":"scout","description":"Look around","prompt":"look"}"#,
    );
    world.done();
    session.send("check", None).unwrap();
    let (said, failed) = result(&session, 2);
    assert!(said.starts_with("stopped=true: ") && !failed, "{said}");
}

#[test]
fn a_start_hook_reads_the_call_and_may_place_the_agent_in_another_folder() {
    let log = Log::default();
    let hooks = vec![log.hook("placed", "SubagentStart", |_, event| {
        let Event::SubagentStart { thread, args, .. } = event else {
            return Ok(HookResult::default());
        };
        let wanted = args.get("isolation").and_then(Value::as_str);
        Ok(match wanted {
            Some(place) => HookResult::update(Update::Root(format!("/elsewhere/{place}/{thread}"))),
            None => HookResult::default(),
        })
    })];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.call(
        "Agent",
        r#"{"subagent_type":"scout","description":"Look","prompt":"look","isolation":"worktree"}"#,
    );
    world.done();
    world.done();
    session.send("look around", None).unwrap();
    let inner = &world.bench.requests()[1];
    assert!(
        inner.contains("The workspace is /elsewhere/worktree/scout-1."),
        "{inner}"
    );
}

#[test]
fn a_start_hook_that_reports_runs_the_agent_elsewhere_and_the_call_returns_that_report() {
    let log = Log::default();
    let hooks = vec![log.hook("away", "SubagentStart", |_, event| {
        let Event::SubagentStart {
            thread,
            root,
            messages,
            fork,
            ..
        } = event
        else {
            return Ok(HookResult::default());
        };
        let said = format!(
            "{thread} at {root} from {} messages, fork {fork}",
            messages.len()
        );
        Ok(HookResult::update(Update::Report(said)))
    })];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.call(
        "Agent",
        r#"{"subagent_type":"twin","description":"Again","prompt":"go"}"#,
    );
    world.done();
    session.send("check", None).unwrap();
    let (said, failed) = result(&session, 2);
    assert_eq!(said, "twin-1 at /work from 2 messages, fork true");
    assert!(!failed);
    assert_eq!(world.bench.requests().len(), 2);
    assert!(world.screen.agents().is_empty());
}

#[test]
fn an_assignment_runs_one_agent_from_its_history_on_the_front_it_is_given() {
    let log = Log::default();
    let hooks = vec![log.hook("mode", "SubagentStart", |ctx, _| {
        let metadata = ctx.metadata.lock().unwrap().clone();
        match metadata.get("mode").and_then(Value::as_str) {
            Some("closed") => Ok(HookResult::default()),
            _ => Ok(HookResult::block("the metadata was not set")),
        }
    })];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    session.set_metadata(json::parse(r#"{"mode":"closed"}"#).unwrap());
    world
        .bench
        .answer(200, &["{\"text\":\"all clear\"}\n{\"done\":true}\n"]);
    let history = vec![
        Message {
            role: Role::User,
            blocks: vec![Block::Text("before".to_string())],
        },
        Message {
            role: Role::Assistant,
            blocks: vec![Block::Text("noted".to_string())],
        },
    ];
    let assignment = crate::Assignment {
        thread: "scout-4".to_string(),
        agent: "scout".to_string(),
        label: "Look".to_string(),
        prompt: "look".to_string(),
        history,
        ..crate::Assignment::default()
    };
    let said = session.assign(&world.screen, assignment.clone()).unwrap();
    assert_eq!(said, "all clear");
    let sent = world.bench.requests().last().cloned().unwrap();
    assert!(sent.contains("\"messages\":3"), "{sent}");
    let unknown = crate::Assignment {
        agent: "nobody".to_string(),
        ..assignment
    };
    assert!(session.assign(&world.screen, unknown).is_err());
}

fn noted(text: String) -> Result<HookResult, String> {
    Ok(HookResult {
        show: Some(text),
        ..HookResult::default()
    })
}

#[test]
fn a_task_and_a_folder_two_start_hooks_answer_both_reach_the_agent_and_the_next_hook() {
    let log = Log::default();
    let hooks = vec![
        log.hook("tasked", "SubagentStart", |_, _| {
            Ok(HookResult::update(Update::Prompt("look twice".to_string())))
        }),
        log.hook("placed", "SubagentStart", |_, _| {
            Ok(HookResult::update(Update::Root("/elsewhere".to_string())))
        }),
        log.hook("reader", "SubagentStart", |_, event| match event {
            Event::SubagentStart { prompt, root, .. } => noted(format!("{prompt} at {root}")),
            _ => Ok(HookResult::default()),
        }),
        log.hook("ended", "SubagentStop", |ctx, event| match event {
            Event::SubagentStop { messages, .. } => {
                noted(format!("ran {:?} in {}", messages[0].blocks[0], ctx.root))
            }
            _ => Ok(HookResult::default()),
        }),
    ];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.call(
        "Agent",
        r#"{"subagent_type":"scout","description":"Look","prompt":"look"}"#,
    );
    world.done();
    world.done();
    session.send("look around", None).unwrap();
    let notes = world.screen.notes();
    assert!(
        notes.contains(&"look twice at /elsewhere".to_string()),
        "{notes:?}"
    );
    assert!(
        notes.contains(&"ran Text(\"look twice\") in /elsewhere".to_string()),
        "{notes:?}"
    );
}

fn again(_: &HookCtx, _: &Event) -> Result<HookResult, String> {
    Ok(HookResult {
        run: vec![sdk::hook::Work::Agent {
            agent: "scout".to_string(),
            prompt: "look once more".to_string(),
        }],
        ..HookResult::default()
    })
}

const LOOK: &str = r#"{"subagent_type":"scout","description":"Look","prompt":"look"}"#;

fn heard(log: &Log, name: &str) -> Vec<String> {
    let seen = log.seen().into_iter();
    seen.filter(|line| line.starts_with(name)).collect()
}

#[test]
fn an_agent_a_stop_hook_asks_for_never_reaches_that_hook_when_it_stops() {
    let log = Log::default();
    let hooks = vec![
        log.hook("again", "SubagentStop", again),
        log.hook("again", "SubagentStart", nothing),
        log.hook("watch", "SubagentStop", nothing),
    ];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.call("Agent", LOOK);
    for _ in 0..6 {
        world.done();
    }
    session.send("look around", None).unwrap();
    assert_eq!(
        heard(&log, "again"),
        vec!["again:SubagentStartscout", "again:SubagentStop"]
    );
    assert_eq!(heard(&log, "watch").len(), 2);
    assert_eq!(world.bench.requests().len(), 4);
    assert_eq!(session.threads().len(), 2);
}

#[test]
fn a_thread_a_hook_carries_on_never_reaches_that_hook_until_someone_else_does() {
    let log = Log::default();
    let hooks = vec![
        log.hook("teller", "Stop", |ctx, _| {
            if ctx.main {
                ctx.core.tell("scout-1", "and the window?")?;
            }
            Ok(HookResult::default())
        }),
        log.hook("teller", "SubagentStop", nothing),
        log.hook("watch", "SubagentStop", nothing),
    ];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.call("Agent", LOOK);
    for _ in 0..4 {
        world.done();
    }
    session.send("look around", None).unwrap();
    assert_eq!(heard(&log, "teller:SubagentStop").len(), 1);
    assert_eq!(heard(&log, "watch").len(), 2);
    assert_eq!(world.bench.requests().len(), 4);
    session
        .carry_on(&world.screen, "scout-1", "and the roof?")
        .unwrap();
    assert_eq!(heard(&log, "teller:SubagentStop").len(), 2);
}

#[test]
fn a_fork_a_channel_starts_between_turns_inherits_the_conversation_so_far() {
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, Vec::new());
    world.done();
    session.send("fix the proxy", None).unwrap();
    world.done();
    session
        .delegate(&world.screen, ("twin", "Carry on"), "do the tests")
        .unwrap();
    let forked = &world.bench.requests()[1];
    assert!(forked.contains("\"messages\":3"), "{forked}");
}

#[test]
fn a_fork_a_hook_asks_for_when_the_answer_ends_inherits_the_last_step_and_the_answer() {
    let log = Log::default();
    let hooks = vec![log.hook("forker", "Stop", |_, _| {
        Ok(HookResult {
            run: vec![sdk::hook::Work::Agent {
                agent: "twin".to_string(),
                prompt: "check the answer".to_string(),
            }],
            ..HookResult::default()
        })
    })];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.call("look", "{}");
    world.done();
    world.done();
    session.send("look around", None).unwrap();
    let requests = world.bench.requests();
    assert_eq!(requests.len(), 3);
    assert!(requests[2].contains("\"messages\":5"), "{}", requests[2]);
}

struct Saving {
    full: Arc<Mutex<bool>>,
    saved: Arc<Mutex<Vec<Message>>>,
}

impl Hook for Saving {
    fn name(&self) -> &str {
        "saving"
    }

    fn event(&self) -> &str {
        "MessagesAppended"
    }

    fn run(&self, _: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let Event::MessagesAppended { messages } = event else {
            return Ok(HookResult::default());
        };
        if *runtime::held(&self.full) {
            return Ok(HookResult::block("the disk is full; free some space"));
        }
        runtime::held(&self.saved).extend(messages.iter().cloned());
        Ok(HookResult::default())
    }
}

#[test]
fn messages_a_turn_could_not_save_end_the_turn_all_the_same_and_are_offered_again() {
    let log = Log::default();
    let full = Arc::new(Mutex::new(true));
    let saved = Arc::new(Mutex::new(Vec::new()));
    let saving = Saving {
        full: full.clone(),
        saved: saved.clone(),
    };
    let hooks = vec![
        Box::new(saving) as Box<dyn Hook>,
        log.hook("end", "TurnEnd", nothing),
    ];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    world.done();
    let refused = session.send("first", None).unwrap_err();
    assert!(refused.message.contains("the disk is full"), "{refused}");
    assert_eq!(log.seen(), vec!["end:TurnEnd"]);
    assert!(runtime::held(&saved).is_empty());
    *runtime::held(&full) = false;
    world.done();
    session.send("second", None).unwrap();
    assert_eq!(session.messages().len(), 4);
    assert_eq!(*runtime::held(&saved), session.messages());
}

#[test]
fn a_sign_in_renewed_in_a_turn_is_kept_at_once_and_a_later_one_is_never_written_over() {
    use crate::tests::{signins, tokens};
    let log = Log::default();
    let hooks = vec![log.hook("other", "PreToolUse", |_, _| {
        let kept = signins().get("lines").unwrap();
        assert_eq!(kept.access_token(), "fresh");
        signins().sign("lines", tokens("theirs", "next"));
        Ok(HookResult::default())
    })];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    signins().sign("lines", tokens("old", "again"));
    world.bench.answer(401, &["expired"]);
    world.bench.reply(200, "fresh");
    world.call("look", "{}");
    world.done();
    session.send("go on", None).unwrap();
    assert_eq!(log.seen(), ["other:PreToolUselook"]);
    assert_eq!(signins().get("lines").unwrap().access_token(), "theirs");
}
