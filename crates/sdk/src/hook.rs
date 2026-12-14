mod answer;
mod event;

pub use answer::{HookResult, Replace, Update, Work};
pub use event::{Ending, Event, Stream};

use crate::tool::ToolCtx;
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
    pub model: Option<&'a str>,
    pub effort: Option<&'a str>,
    pub prefix: Prefix,
    pub system: Option<&'a str>,
    pub messages: Vec<Message>,
}

pub trait Core {
    fn messages(&self) -> Vec<Message>;

    fn skills(&self) -> Vec<String>;

    fn llm(&self, request: Llm) -> Result<String, String>;

    fn tool(&self, name: &str, args: &Value) -> Result<String, String>;

    fn fire(&self, event: &Event) -> HookResult;
}

#[cfg(test)]
mod tests;
