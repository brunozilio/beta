use json::Value;
use sdk::hook::{By, Core, Event, Hook, HookCtx, HookResult, Llm, SpanRef, TurnRef, Work};
use sdk::{Message, Past, ToolCtx};
use std::sync::Mutex;
use testkit::{Bench, Memory, Screen, Shelf};

#[derive(Default)]
pub struct Bed {
    pub disk: Memory,
    pub screen: Screen,
    pub bench: Bench,
    pub shelf: Shelf,
}

impl Bed {
    pub fn ctx(&self) -> ToolCtx<'_> {
        ToolCtx {
            root: "/work",
            agent: "main",
            files: &self.disk,
            shell: &self.disk,
            front: &self.screen,
            http: &self.bench,
            clock: &self.bench,
            random: &self.bench,
            vault: &self.shelf,
            core: None,
        }
    }
}

pub fn past(tool: &str, args: &str, ok: bool) -> Past {
    Past {
        tool: tool.to_string(),
        args: args.to_string(),
        ok,
    }
}

pub struct Still {
    pub messages: Vec<Message>,
    pub metadata: Mutex<Value>,
    pub task: Mutex<Option<String>>,
}

impl Default for Still {
    fn default() -> Self {
        Still {
            messages: Vec::new(),
            metadata: Mutex::new(Value::Object(Vec::new())),
            task: Mutex::new(None),
        }
    }
}

impl Core for Still {
    fn messages(&self) -> Vec<Message> {
        self.messages.clone()
    }

    fn skills(&self) -> Vec<String> {
        Vec::new()
    }

    fn llm(&self, _request: Llm) -> Result<String, String> {
        Err("no model in this test".to_string())
    }

    fn tool(&self, _name: &str, _args: &Value) -> Result<String, String> {
        Err("no tool in this test".to_string())
    }

    fn fire(&self, _event: &Event) -> HookResult {
        HookResult::default()
    }

    fn set_task(&self, task: Option<&str>) {
        *self
            .task
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = task.map(str::to_string);
    }
}

pub fn fired(hooks: &[Box<dyn Hook>], tools: &ToolCtx, event: &Event, main: bool) -> HookResult {
    fired_in(hooks, tools, event, (main, &Still::default()))
}

pub fn fired_in(
    hooks: &[Box<dyn Hook>],
    tools: &ToolCtx,
    event: &Event,
    (main, still): (bool, &Still),
) -> HookResult {
    let ctx = HookCtx {
        session: "session",
        metadata: &still.metadata,
        turn: TurnRef::default(),
        thread: if main { "main" } else { "explore-1" },
        main,
        by: By::Agent("main"),
        root: tools.root,
        tools,
        core: still,
        span: SpanRef::default(),
    };
    let mut all = HookResult::default();
    let listening = hooks
        .iter()
        .filter(|hook| hook.event() == event.name() && hook.agents().covers(main));
    for hook in listening {
        let shown = all.update.as_ref().and_then(|update| event.updated(update));
        let answer = hook.run(&ctx, &shown.unwrap_or(*event)).unwrap_or_default();
        all.context = match (all.context.take(), answer.context) {
            (Some(before), Some(more)) => Some(format!("{before}\n\n{more}")),
            (before, more) => before.or(more),
        };
        all.block = all.block.or(answer.block);
        all.confirm = all.confirm.or(answer.confirm);
        all.allow |= answer.allow;
        all.run.extend(answer.run);
        all.update = answer.update.or(all.update);
    }
    all
}

pub fn woke(answer: &HookResult) -> Vec<String> {
    let said = answer.run.iter().filter_map(|work| match work {
        Work::Message(text) => Some(text.clone()),
        Work::Tool { .. } | Work::Agent { .. } => None,
    });
    said.collect()
}
