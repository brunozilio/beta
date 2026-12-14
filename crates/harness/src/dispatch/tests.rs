use super::{Moment, Reach, Started, fire};
use json::Value;
use sdk::hook::{Agents, Event, Hook, HookCtx, HookResult, Llm, Replace, SpanRef, TurnRef, Update};
use sdk::{Block, Message, Past, Role};
use std::sync::{Arc, Mutex};
use testkit::{Rig, Screen};

type Answer = fn(&HookCtx, &Event) -> Result<HookResult, String>;

struct Fake {
    name: &'static str,
    event: &'static str,
    tools: Option<Vec<&'static str>>,
    agents: Agents,
    answer: Answer,
    seen: Arc<Mutex<Vec<String>>>,
}

impl Hook for Fake {
    fn name(&self) -> &str {
        self.name
    }

    fn event(&self) -> &str {
        self.event
    }

    fn tools(&self) -> Option<Vec<&str>> {
        self.tools.clone()
    }

    fn agents(&self) -> Agents {
        self.agents
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let detail = match event {
            Event::SystemPrompt { system, .. } => system.to_string(),
            Event::UserPromptSubmit { text, .. } => text.to_string(),
            _ => String::new(),
        };
        let line = format!("{}:{}:{detail}", self.name, event.name());
        runtime::held(&self.seen).push(line);
        (self.answer)(ctx, event)
    }
}

fn quiet(_: &HookCtx, _: &Event) -> Result<HookResult, String> {
    Ok(HookResult::default())
}

struct Board {
    seen: Arc<Mutex<Vec<String>>>,
}

impl Board {
    fn new() -> Self {
        Board {
            seen: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn hook(&self, name: &'static str, event: &'static str, answer: Answer) -> Box<dyn Hook> {
        Box::new(Fake {
            name,
            event,
            tools: None,
            agents: Agents::All,
            answer,
            seen: self.seen.clone(),
        })
    }

    fn seen(&self) -> Vec<String> {
        runtime::held(&self.seen).clone()
    }
}

struct Still;

impl Reach for Still {
    fn messages(&self) -> Vec<Message> {
        Vec::new()
    }

    fn skills(&self) -> Vec<String> {
        vec!["tidy".to_string()]
    }

    fn llm(&self, started: &Started, request: Llm) -> Result<String, String> {
        Ok(format!("{} for {:?}", request.label, started))
    }

    fn tool(&self, _started: &Started, name: &str, _args: &Value) -> Result<String, String> {
        Err(format!("no {name} here"))
    }
}

fn fired(hooks: &[Box<dyn Hook>], screen: &Screen, main: bool, event: &Event) -> HookResult {
    let rig = Rig::new();
    let tools = rig.ctx();
    let metadata = Mutex::new(Value::Object(Vec::new()));
    let task = Mutex::new(None);
    let moment = Moment {
        hooks,
        own: &[],
        front: screen,
        session: "s1",
        metadata: &metadata,
        task: &task,
        turn: TurnRef::default(),
        thread: if main { "main" } else { "scout-1" },
        main,
        tools: &tools,
        started: &[],
        reach: &Still,
        span: SpanRef::default(),
    };
    fire(&moment, event)
}

fn stop() -> Event<'static> {
    Event::Stop { answer: "done" }
}

#[test]
fn a_block_wins_and_the_hooks_after_it_are_not_asked() {
    let board = Board::new();
    let hooks = vec![
        board.hook("first", "Stop", |_, _| {
            Ok(HookResult {
                show: Some("checked".to_string()),
                allow: true,
                ..HookResult::default()
            })
        }),
        board.hook("guard", "Stop", |_, _| Ok(HookResult::block("tests first"))),
        board.hook("late", "Stop", quiet),
    ];
    let screen = Screen::default();
    let answer = fired(&hooks, &screen, true, &stop());
    assert_eq!(answer.block.as_deref(), Some("tests first"));
    assert_eq!(board.seen(), vec!["first:Stop:", "guard:Stop:"]);
    assert_eq!(screen.notes(), vec!["checked"]);
}

#[test]
fn contexts_and_lines_add_up_the_first_confirm_stays_and_any_allow_counts() {
    let board = Board::new();
    let hooks = vec![
        board.hook("one", "Stop", |_, _| {
            Ok(HookResult {
                context: Some("run the tests".to_string()),
                confirm: Some("first reason".to_string()),
                ..HookResult::default()
            })
        }),
        board.hook("two", "Stop", |_, _| {
            Ok(HookResult {
                context: Some("mind the docs".to_string()),
                confirm: Some("second reason".to_string()),
                allow: true,
                ..HookResult::default()
            })
        }),
    ];
    let answer = fired(&hooks, &Screen::default(), true, &stop());
    assert_eq!(
        answer.context.as_deref(),
        Some("run the tests\n\nmind the docs")
    );
    assert_eq!(answer.confirm.as_deref(), Some("first reason"));
    assert!(answer.allow);
}

#[test]
fn the_first_replacement_of_messages_wins_and_a_later_one_is_dropped_with_a_note() {
    let board = Board::new();
    let hooks = vec![
        board.hook("early", "ContextFull", |_, _| {
            Ok(HookResult {
                messages: Some(Replace {
                    from: 0,
                    to: None,
                    with: Vec::new(),
                }),
                ..HookResult::default()
            })
        }),
        board.hook("later", "ContextFull", |_, _| {
            Ok(HookResult {
                messages: Some(Replace {
                    from: 1,
                    to: None,
                    with: Vec::new(),
                }),
                ..HookResult::default()
            })
        }),
    ];
    let screen = Screen::default();
    let full = Event::ContextFull {
        used: 10,
        window: 12,
    };
    let answer = fired(&hooks, &screen, true, &full);
    assert_eq!(answer.messages.map(|kept| kept.from), Some(0));
    assert_eq!(screen.notes().len(), 1);
    assert!(screen.notes()[0].contains("later"));
}

#[test]
fn each_hook_gets_the_value_the_one_before_it_answered() {
    let board = Board::new();
    let hooks = vec![
        board.hook("short", "SystemPrompt", |_, event| match event {
            Event::SystemPrompt { system, .. } => {
                Ok(HookResult::update(Update::System(format!("{system} +a"))))
            }
            _ => Ok(HookResult::default()),
        }),
        board.hook("long", "SystemPrompt", |_, event| match event {
            Event::SystemPrompt { system, .. } => {
                Ok(HookResult::update(Update::System(format!("{system} +b"))))
            }
            _ => Ok(HookResult::default()),
        }),
    ];
    let built = Event::SystemPrompt {
        system: "base",
        agents: &[],
        skills: &[],
    };
    let answer = fired(&hooks, &Screen::default(), true, &built);
    assert_eq!(
        answer.update,
        Some(Update::System("base +a +b".to_string()))
    );
    assert_eq!(
        board.seen(),
        vec!["short:SystemPrompt:base", "long:SystemPrompt:base +a"]
    );
}

#[test]
fn a_failing_hook_blocks_where_it_guards_and_is_only_noted_elsewhere() {
    let board = Board::new();
    let hooks = vec![
        board.hook("broken", "UserPromptSubmit", |_, _| {
            Err("no config".to_string())
        }),
        board.hook("broken", "Stop", |_, _| Err("no config".to_string())),
    ];
    let message = Message {
        role: Role::User,
        blocks: vec![Block::Text("hi".to_string())],
    };
    let prompt = Event::UserPromptSubmit {
        text: "hi",
        message: &message,
        room: sdk::hook::Room::default(),
    };
    let screen = Screen::default();
    let guarded = fired(&hooks, &screen, true, &prompt);
    assert_eq!(
        guarded.block.as_deref(),
        Some("the broken hook failed: no config")
    );
    let open = fired(&hooks, &screen, true, &stop());
    assert!(open.is_empty());
    assert_eq!(
        screen.notes(),
        vec!["The broken hook failed at Stop: no config"]
    );
}

#[test]
fn a_hook_hears_only_its_event_its_tools_and_its_agents() {
    let board = Board::new();
    let mut hooks = vec![board.hook("other", "Idle", quiet)];
    hooks.push(Box::new(Fake {
        name: "bash",
        event: "PostToolUse",
        tools: Some(vec!["Bash"]),
        agents: Agents::All,
        answer: quiet,
        seen: board.seen.clone(),
    }));
    hooks.push(Box::new(Fake {
        name: "subagents",
        event: "PostToolUse",
        tools: None,
        agents: Agents::Subagents,
        answer: quiet,
        seen: board.seen.clone(),
    }));
    let past = |tool: &str| Past {
        tool: tool.to_string(),
        args: "{}".to_string(),
        ok: true,
    };
    let (read, bash) = (past("Read"), past("Bash"));
    let screen = Screen::default();
    fired(
        &hooks,
        &screen,
        true,
        &Event::PostToolUse {
            past: &read,
            text: "",
        },
    );
    fired(
        &hooks,
        &screen,
        true,
        &Event::PostToolUse {
            past: &bash,
            text: "",
        },
    );
    fired(
        &hooks,
        &screen,
        false,
        &Event::PostToolUse {
            past: &read,
            text: "",
        },
    );
    assert_eq!(
        board.seen(),
        vec!["bash:PostToolUse:", "subagents:PostToolUse:"]
    );
}

#[test]
fn an_event_a_hook_fires_reaches_the_others_but_never_itself() {
    let board = Board::new();
    let hooks = vec![
        board.hook("caller", "Ping", |ctx, _| {
            let input = Value::Null;
            let echoed = ctx.core.fire(&Event::Custom {
                name: "Ping",
                input: &input,
            });
            Ok(HookResult {
                context: echoed.context,
                ..HookResult::default()
            })
        }),
        board.hook("echo", "Ping", |ctx, _| {
            let by = format!("{:?}", ctx.by);
            Ok(HookResult::context(by))
        }),
    ];
    let input = Value::Null;
    let ping = Event::Custom {
        name: "Ping",
        input: &input,
    };
    let answer = fired(&hooks, &Screen::default(), true, &ping);
    assert_eq!(
        board.seen(),
        vec!["caller:Ping:", "echo:Ping:", "echo:Ping:"]
    );
    assert_eq!(
        answer.context.as_deref(),
        Some("Hook { hook: \"caller\", event: \"Ping\" }\n\nAgent(\"main\")")
    );
}

#[test]
fn the_core_handle_tells_the_reach_which_hook_asks() {
    let board = Board::new();
    let hooks = vec![board.hook("judge", "Stop", |ctx, _| {
        let said = ctx.core.llm(Llm {
            label: "verdict",
            ..Llm::default()
        })?;
        let skills = ctx.core.skills().join(",");
        let tool = ctx.core.tool("look", &Value::Null).unwrap_err();
        Ok(HookResult::context(format!("{said} | {skills} | {tool}")))
    })];
    let answer = fired(&hooks, &Screen::default(), true, &stop());
    assert_eq!(
        answer.context.as_deref(),
        Some("verdict for [(\"judge\", \"Stop\")] | tidy | no look here")
    );
}
