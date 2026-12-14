use super::{hooks, insert};

#[test]
fn a_broken_hook_says_whether_the_configuration_or_the_workspace_holds_it() {
    let broken = json::parse(r#"[{"on":"never","command":"x"}]"#).unwrap();
    let fine = json::parse(r#"[{"on":"stop","command":"make check"}]"#).unwrap();
    let refused = hooks("/home", Some(&broken), &fine)
        .err()
        .unwrap_or_default();
    assert!(refused.contains("hooks in the configuration"), "{refused}");
    let refused = hooks("/home", Some(&fine), &broken)
        .err()
        .unwrap_or_default();
    assert!(refused.contains("hooks of the workspace"), "{refused}");
    assert_eq!(hooks("/home", None, &fine).map(|made| made.len()), Ok(4));
}

#[test]
fn the_command_hooks_go_before_the_context_hook_so_a_refused_message_is_never_compacted() {
    let mut listed = crate::hooks::compaction();
    let fine = json::parse("[]").unwrap();
    insert(&mut listed, hooks("/home", None, &fine).unwrap_or_default());
    let names: Vec<&str> = listed.iter().map(|hook| hook.name()).collect();
    let commands = names.iter().position(|name| *name == "command_hooks");
    let context = names.iter().position(|name| *name == "context");
    assert!(commands < context, "{names:?}");
}

use crate::hooks::reminders::testing::{Bed, Still, fired, past};
use json::Value;
use sdk::Attempt;
use sdk::hook::{By, Core, Event, Hook, HookCtx, HookResult, Llm, Room, SpanRef, TurnRef};
use sdk::ports::Files;
use sdk::{Block, Message, Role};

fn listed(text: &str) -> Vec<Box<dyn Hook>> {
    let workspace = json::parse(text).unwrap();
    hooks("/home", None, &workspace).unwrap_or_default()
}

fn attempt<'a>(args: &'a Value, tools: &'a sdk::ToolCtx) -> Attempt<'a> {
    Attempt {
        tool: "Write",
        args,
        read_only: false,
        edits: true,
        paths: &[],
        root: "/work",
        files: tools.files,
        skill: None,
    }
}

#[test]
fn a_failing_command_blocks_the_call_it_guards_and_reads_the_event_from_its_file() {
    let bed = Bed::default();
    let shell = super::run::tests::Peeking::new(&bed.disk);
    let tools = sdk::ToolCtx {
        shell: &shell,
        ..bed.ctx()
    };
    let hooks = listed(r#"[{"on":"before_tool","tool":"Write","command":"./deny"}]"#);
    bed.disk.output(1, "notes are frozen today\n");
    let args = json::parse(r#"{"file_path":"a.txt"}"#).unwrap();
    let attempt = attempt(&args, &tools);
    let event = Event::PreToolUse {
        attempt: &attempt,
        past: &[],
    };
    let answer = fired(&hooks, &tools, &event, true);
    assert_eq!(answer.block.as_deref(), Some("notes are frozen today"));
    assert_eq!(bed.disk.commands(), vec!["./deny"]);
    let (path, text) = shell.seen().remove(0);
    let given = (sys::brand::variable("HOOK_EVENT"), path.clone());
    assert_eq!(bed.disk.environments(), vec![vec![given]]);
    assert!(!bed.disk.exists(&path));
    let event = json::parse(&text).unwrap();
    assert_eq!(
        event.get("event").and_then(Value::as_str),
        Some("before_tool")
    );
    assert_eq!(event.get("tool").and_then(Value::as_str), Some("Write"));
    assert!(
        fired(&hooks, &tools, &event_for_subagent(&attempt), false)
            .block
            .is_none()
    );
}

fn event_for_subagent<'a>(attempt: &'a Attempt<'a>) -> Event<'a> {
    Event::PreToolUse { attempt, past: &[] }
}

#[test]
fn what_a_command_prints_reaches_the_model_with_the_prompt_and_after_a_tool() {
    let bed = Bed::default();
    let tools = bed.ctx();
    let hooks =
        listed(r#"[{"on":"prompt","command":"./context"},{"on":"after_tool","command":"./lint"}]"#);
    bed.disk.output(0, "today is release day");
    bed.disk.output(0, "lint: 2 warnings");
    let message = Message {
        role: Role::User,
        blocks: vec![Block::Text("go".to_string())],
    };
    let prompt = Event::UserPromptSubmit {
        text: "go",
        message: &message,
        room: Room::default(),
    };
    let said = fired(&hooks, &tools, &prompt, true);
    assert_eq!(said.context.as_deref(), Some("today is release day"));
    let looked = past("look", "{}", true);
    let after = Event::PostToolUse {
        past: &looked,
        text: "seen",
    };
    let said = fired(&hooks, &tools, &after, true);
    assert_eq!(said.context.as_deref(), Some("lint: 2 warnings"));
}

#[test]
fn a_prompt_command_that_fails_refuses_the_message() {
    let bed = Bed::default();
    let tools = bed.ctx();
    let hooks = listed(r#"[{"on":"prompt","command":"./policy"}]"#);
    bed.disk.output(2, "no secrets in prompts");
    let message = Message {
        role: Role::User,
        blocks: vec![Block::Text("my password is x".to_string())],
    };
    let prompt = Event::UserPromptSubmit {
        text: "my password is x",
        message: &message,
        room: Room::default(),
    };
    let said = fired(&hooks, &tools, &prompt, true);
    assert_eq!(said.block.as_deref(), Some("no secrets in prompts"));
}

struct Reviewer(Still);

impl Core for Reviewer {
    fn messages(&self) -> Vec<Message> {
        Vec::new()
    }

    fn skills(&self) -> Vec<String> {
        Vec::new()
    }

    fn llm(&self, request: Llm) -> Result<String, String> {
        self.0.llm(request)
    }

    fn tool(&self, name: &str, args: &Value) -> Result<String, String> {
        self.0.tool(name, args)
    }

    fn agent(&self, name: &str, prompt: &str) -> Result<String, String> {
        match (name, prompt.starts_with("Were the tests run?")) {
            ("scout", true) => Ok("BLOCK: run the tests".to_string()),
            _ => Err(format!(
                "a hook names the agent `{name}`, which does not exist"
            )),
        }
    }

    fn fire(&self, event: &Event) -> HookResult {
        self.0.fire(event)
    }
}

#[test]
fn a_stop_agent_that_answers_block_sends_the_model_back_with_its_reason() {
    let bed = Bed::default();
    let tools = bed.ctx();
    let hooks = listed(r#"[{"on":"stop","agent":"scout","prompt":"Were the tests run?"}]"#);
    let reviewer = Reviewer(Still::default());
    let ctx = HookCtx {
        session: "session",
        metadata: &reviewer.0.metadata,
        turn: TurnRef::default(),
        thread: "main",
        main: true,
        by: By::Agent("main"),
        root: "/work",
        tools: &tools,
        core: &reviewer,
        span: SpanRef::default(),
    };
    let stop = Event::Stop { answer: "done" };
    let answer = hooks[3].run(&ctx, &stop).unwrap_or_default();
    assert_eq!(answer.block.as_deref(), Some("run the tests"));
    let unknown = listed(r#"[{"on":"stop","agent":"ghost","prompt":"x"}]"#);
    let answer = unknown[3].run(&ctx, &stop).unwrap_or_default();
    assert!(answer.block.unwrap_or_default().contains("does not exist"));
}
