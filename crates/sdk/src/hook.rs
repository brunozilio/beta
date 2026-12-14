mod answer;
mod custom;
mod event;

pub use answer::{HookResult, Replace, Update, Work};
pub use custom::{BUILT_IN, custom};
pub use event::{Ending, Event, Room, Stream};

use crate::model::Hit;
use crate::tool::ToolCtx;
use crate::trace::{Span, Tracer};
use crate::turn::Message;
use json::Value;
use std::sync::Mutex;

pub trait Hook: Send + Sync {
    fn name(&self) -> &str;

    fn event(&self) -> &str;

    fn tools(&self) -> Option<Vec<&str>> {
        None
    }

    fn agents(&self) -> Agents {
        Agents::All
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Agents {
    #[default]
    All,
    Main,
    Subagents,
}

impl Agents {
    pub fn covers(self, main: bool) -> bool {
        match self {
            Agents::All => true,
            Agents::Main => main,
            Agents::Subagents => !main,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By<'a> {
    Agent(&'a str),
    Hook { hook: &'a str, event: &'a str },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TurnRef {
    pub number: u64,
    pub started_ms: i64,
    pub calls: u64,
}

pub struct HookCtx<'a> {
    pub session: &'a str,
    pub metadata: &'a Mutex<Value>,
    pub turn: TurnRef,
    pub thread: &'a str,
    pub main: bool,
    pub by: By<'a>,
    pub root: &'a str,
    pub tools: &'a ToolCtx<'a>,
    pub core: &'a dyn Core,
    pub span: SpanRef<'a>,
}

impl HookCtx<'_> {
    pub fn cancelled(&self) -> bool {
        self.tools.front.cancelled()
    }
}

#[derive(Clone, Copy, Default)]
pub struct SpanRef<'a> {
    pub trace: &'a str,
    pub id: &'a str,
    pub tracer: Option<&'a dyn Tracer>,
}

impl SpanRef<'_> {
    pub fn record(&self, mut span: Span) {
        let Some(tracer) = self.tracer else {
            return;
        };
        if span.trace.is_empty() {
            span.trace = self.trace.to_string();
        }
        if span.parent.is_empty() {
            span.parent = self.id.to_string();
        }
        tracer.record(span);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Prefix {
    Main,
    #[default]
    None,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Llm<'a> {
    pub label: &'a str,
    pub shown: bool,
    pub model: Option<&'a str>,
    pub effort: Option<&'a str>,
    pub prefix: Prefix,
    pub system: Option<&'a str>,
    pub messages: Vec<Message>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thread {
    pub id: String,
    pub agent: String,
    pub label: String,
}

pub const NO_SEARCH: &str =
    "the provider in use offers no web search; check `searches` before calling `search`";

pub trait Core {
    fn messages(&self) -> Vec<Message>;

    fn skills(&self) -> Vec<String>;

    fn llm(&self, request: Llm) -> Result<String, String>;

    fn tool(&self, name: &str, args: &Value) -> Result<String, String>;

    fn agent(&self, name: &str, _prompt: &str) -> Result<String, String> {
        Err(format!(
            "the agent {name} can run for a hook only while a turn runs"
        ))
    }

    fn fire(&self, event: &Event) -> HookResult;

    fn set_task(&self, _task: Option<&str>) {}

    fn set_metadata(&self, _metadata: Value) {}

    fn span(&self) -> (String, String) {
        (String::new(), String::new())
    }

    fn session(&self) -> String {
        String::new()
    }

    fn turn(&self) -> TurnRef {
        TurnRef::default()
    }

    fn by(&self) -> Option<By<'_>> {
        None
    }

    fn threads(&self) -> Vec<Thread> {
        Vec::new()
    }

    fn tell(&self, thread: &str, _message: &str) -> Result<String, String> {
        Err(format!(
            "no agent thread of this session is called {thread}; use the id of a thread an agent ran in"
        ))
    }

    fn searches(&self) -> bool {
        false
    }

    fn search(&self, _query: &str) -> Result<Vec<Hit>, String> {
        Err(NO_SEARCH.to_string())
    }
}

#[cfg(test)]
mod tests;
