mod event;

pub use event::{BUILT_IN, Event, custom};

use crate::workflow::failure::Failure;
use crate::workflow::span::SpanRef;
use json::Value;

pub trait Hook: Send + Sync {
    fn name(&self) -> &str;

    fn event(&self) -> &str;

    fn steps(&self) -> Option<Vec<&str>> {
        None
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String>;
}

pub fn covers(hook: &dyn Hook, event: &Event, node: Option<&str>) -> bool {
    if hook.event() != event.name() {
        return false;
    }
    match (hook.steps(), node) {
        (None, _) => true,
        (Some(steps), Some(node)) => steps.contains(&node),
        (Some(_), None) => false,
    }
}

pub struct HookCtx<'a> {
    pub run: &'a str,
    pub workflow: &'a str,
    pub version: u32,
    pub node: Option<&'a str>,
    pub visit: u32,
    pub attempt: u32,
    pub span: SpanRef<'a>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Update {
    Input(Value),
    Output(Value),
    Failure(Failure),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct HookResult {
    pub block: Option<String>,
    pub update: Option<Update>,
    pub notes: Vec<String>,
}

impl HookResult {
    pub fn block(reason: impl Into<String>) -> HookResult {
        HookResult {
            block: Some(reason.into()),
            ..HookResult::default()
        }
    }

    pub fn update(update: Update) -> HookResult {
        HookResult {
            update: Some(update),
            ..HookResult::default()
        }
    }

    pub fn note(note: impl Into<String>) -> HookResult {
        HookResult {
            notes: vec![note.into()],
            ..HookResult::default()
        }
    }
}

#[cfg(test)]
mod tests;
