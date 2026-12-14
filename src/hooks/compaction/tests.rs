use super::hooks;
use crate::hooks::reminders::testing::Bed;
use crate::prompts::{CONTINUES, FULL, OVERFLOWED, SUMMARIZER};
use json::Value;
use sdk::hook::{By, Core, Event, HookCtx, HookResult, Llm, Prefix, SpanRef, TurnRef};
use sdk::{Block, Message, Role};
use std::sync::Mutex;

type Asked = (Prefix, Option<String>, Vec<Message>);

struct Scripted {
    messages: Vec<Message>,
    replies: Mutex<Vec<Result<String, String>>>,
    asked: Mutex<Vec<Asked>>,
}

impl Scripted {
    fn new(replies: Vec<Result<&str, &str>>) -> Self {
        let replies = replies
            .into_iter()
            .rev()
            .map(|reply| reply.map(str::to_string).map_err(str::to_string));
        Scripted {
            messages: vec![said(Role::User, "one"), said(Role::Assistant, "two")],
            replies: Mutex::new(replies.collect()),
            asked: Mutex::new(Vec::new()),
        }
    }
}

impl Core for Scripted {
    fn messages(&self) -> Vec<Message> {
        self.messages.clone()
    }

    fn skills(&self) -> Vec<String> {
        Vec::new()
    }

    fn llm(&self, request: Llm) -> Result<String, String> {
        let system = request.system.map(str::to_string);
        let seen = (request.prefix, system, request.messages.clone());
        self.asked.lock().unwrap().push(seen);
        self.replies
            .lock()
            .unwrap()
            .pop()
            .unwrap_or_else(|| Err("no reply left".to_string()))
    }

    fn tool(&self, _name: &str, _args: &Value) -> Result<String, String> {
        Err("no tool in this test".to_string())
    }

    fn fire(&self, _event: &Event) -> HookResult {
        HookResult::default()
    }
}

fn said(role: Role, text: &str) -> Message {
    Message {
        role,
        blocks: vec![Block::Text(text.to_string())],
    }
}

fn answered(core: &Scripted, event: &Event) -> HookResult {
    let bed = Bed::default();
    let tools = bed.ctx();
    let metadata = Mutex::new(Value::Object(Vec::new()));
    let ctx = HookCtx {
        session: "session",
        metadata: &metadata,
        turn: TurnRef::default(),
        thread: "main",
        main: true,
        by: By::Agent("main"),
        root: "/work",
        tools: &tools,
        core,
        span: SpanRef::default(),
    };
    let hook = hooks()
        .into_iter()
        .find(|hook| hook.event() == event.name());
    hook.map(|hook| hook.run(&ctx, event).unwrap())
        .unwrap_or_default()
}

fn full(refused: bool) -> Event<'static> {
    Event::ContextFull {
        used: 900,
        limit: 900,
        window: 1_000,
        refused,
    }
}

#[test]
fn a_full_window_is_summarized_on_the_main_prefix_and_said_on_screen() {
    let core = Scripted::new(vec![Ok("<summary>the work</summary>")]);
    let answer = answered(&core, &full(false));
    assert_eq!(answer.show.as_deref(), Some(FULL));
    let replace = answer.messages.unwrap();
    assert_eq!((replace.from, replace.to), (0, Some(1)));
    assert_eq!(
        replace.with[0].blocks,
        vec![Block::Reminder(format!("{CONTINUES}\n\nthe work"))]
    );
    let asked = core.asked.lock().unwrap();
    assert_eq!(asked[0].0, Prefix::Main);
    let last = asked[0].2.last().unwrap();
    assert!(matches!(&last.blocks[1], Block::Reminder(text) if text.starts_with(SUMMARIZER)));
}

#[test]
fn a_turn_refused_as_too_long_is_summarized_from_a_transcript_alone() {
    let core = Scripted::new(vec![Ok("<summary>the work</summary>")]);
    let answer = answered(&core, &full(true));
    assert_eq!(answer.show.as_deref(), Some(OVERFLOWED));
    let asked = core.asked.lock().unwrap();
    assert_eq!(asked[0].0, Prefix::None);
    assert_eq!(asked[0].1.as_deref(), Some(SUMMARIZER));
}

#[test]
fn a_failed_automatic_compaction_is_said_and_changes_nothing() {
    let core = Scripted::new(vec![Err("refused"), Ok("  ")]);
    let answer = answered(&core, &full(false));
    assert!(answer.messages.is_none());
    let shown = answer.show.unwrap();
    assert!(shown.starts_with("Compaction skipped: "), "{shown}");
}

#[test]
fn a_compaction_asked_for_keeps_only_the_last_answer_and_a_failure_blocks_it() {
    let core = Scripted::new(vec![Ok("<summary>s</summary>")]);
    let asked = Event::Compact {
        focus: "the names",
        window: 1_000,
    };
    let answer = answered(&core, &asked);
    assert_eq!(answer.messages.map(|replace| replace.to), Some(Some(1)));
    assert!(answer.show.is_none());
    let core = Scripted::new(vec![Ok("<summary>"), Ok("")]);
    let answer = answered(&core, &asked);
    assert!(answer.block.unwrap().contains("try /compact again"));
}
