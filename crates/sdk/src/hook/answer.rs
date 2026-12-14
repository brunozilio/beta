use crate::turn::{Block, Message};
use json::Value;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct HookResult {
    pub context: Option<String>,
    pub show: Option<String>,
    pub block: Option<String>,
    pub confirm: Option<String>,
    pub allow: bool,
    pub messages: Option<Replace>,
    pub run: Vec<Work>,
    pub update: Option<Update>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Replace {
    pub from: usize,
    pub to: Option<usize>,
    pub with: Vec<Message>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Work {
    Message(String),
    Tool { tool: String, args: Value },
    Agent { agent: String, prompt: String },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Update {
    System(String),
    Prompt(String),
    Args(Value),
    Text(String),
    Shown(String),
    Task(String),
    Root(String),
    Report(String),
    Request {
        system: Option<String>,
        messages: Option<Vec<Message>>,
    },
    Groups(Vec<Vec<usize>>),
}

impl HookResult {
    pub fn context(text: impl Into<String>) -> Self {
        HookResult {
            context: Some(text.into()),
            ..HookResult::default()
        }
    }

    pub fn block(reason: impl Into<String>) -> Self {
        HookResult {
            block: Some(reason.into()),
            ..HookResult::default()
        }
    }

    pub fn update(update: Update) -> Self {
        HookResult {
            update: Some(update),
            ..HookResult::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == HookResult::default()
    }
}

impl Update {
    pub fn then(self, later: Update) -> Update {
        match (self, later) {
            (
                Update::Request { system, messages },
                Update::Request {
                    system: later_system,
                    messages: later_messages,
                },
            ) => Update::Request {
                system: later_system.or(system),
                messages: later_messages.or(messages),
            },
            (_, later) => later,
        }
    }
}

impl Replace {
    pub fn applied(&self, messages: &mut Vec<Message>) -> Result<(), String> {
        let to = self.to.unwrap_or(messages.len());
        if self.from > to || to > messages.len() {
            return Err(format!(
                "the replacement {}..{to} falls outside the {} messages of the conversation; answer a range inside it",
                self.from,
                messages.len()
            ));
        }
        let mut replaced = messages.clone();
        replaced.splice(self.from..to, self.with.iter().cloned());
        if unpaired(&replaced) > unpaired(messages) {
            return Err("the replacement leaves a tool result without its call just before it, or a call without its result just after it; keep each call with its result, or replace both".to_string());
        }
        *messages = replaced;
        Ok(())
    }
}

fn call(block: &Block) -> Option<&str> {
    match block {
        Block::ToolUse { id, .. } => Some(id),
        _ => None,
    }
}

fn result(block: &Block) -> Option<&str> {
    match block {
        Block::ToolResult { id, .. } => Some(id),
        _ => None,
    }
}

fn unpaired(messages: &[Message]) -> usize {
    let mut alone = 0;
    let mut called: Vec<&str> = Vec::new();
    for (at, message) in messages.iter().enumerate() {
        let answered: Vec<&str> = message.blocks.iter().filter_map(result).collect();
        alone += answered.iter().filter(|id| !called.contains(id)).count();
        called = message.blocks.iter().filter_map(call).collect();
        if let Some(next) = messages.get(at + 1) {
            let answers: Vec<&str> = next.blocks.iter().filter_map(result).collect();
            alone += called.iter().filter(|id| !answers.contains(id)).count();
        }
    }
    alone
}
