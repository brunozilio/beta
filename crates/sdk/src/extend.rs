use crate::hook::Hook;
use crate::ports::Files;
use crate::tool::ToolCtx;
use json::Value;

pub trait Agent: Send + Sync {
    fn name(&self) -> &str;

    fn description(&self) -> &str;

    fn instructions(&self) -> &str;

    fn tools(&self) -> Option<Vec<&str>> {
        None
    }

    fn read_only(&self) -> bool {
        false
    }

    fn tier(&self) -> Option<&str> {
        None
    }

    fn effort(&self) -> Option<&str> {
        None
    }

    fn inherits(&self) -> bool {
        false
    }

    fn model(&self) -> Option<&str> {
        None
    }

    fn skills(&self) -> Option<Vec<&str>> {
        None
    }

    fn subagents(&self) -> Option<Vec<&str>> {
        None
    }

    fn hooks(&self) -> &[Box<dyn Hook>] {
        &[]
    }
}

pub trait Skill: Send + Sync {
    fn name(&self) -> &str;

    fn description(&self) -> &str;

    fn instructions(&self) -> &str;

    fn user_invocable(&self) -> bool {
        true
    }

    fn allows(&self, _attempt: &Attempt) -> bool {
        false
    }
}

pub struct Attempt<'a> {
    pub tool: &'a str,
    pub args: &'a Value,
    pub read_only: bool,
    pub edits: bool,
    pub paths: &'a [String],
    pub root: &'a str,
    pub files: &'a dyn Files,
    pub skill: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Ask,
    Confirm(String),
    Deny(String),
}

pub trait Mode: Send + Sync {
    fn name(&self) -> &'static str;

    fn footer(&self) -> &'static str;

    fn decide(&self, attempt: &Attempt) -> Decision;

    fn instructions(&self) -> &'static str {
        ""
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Past {
    pub tool: String,
    pub args: String,
    pub ok: bool,
}

pub trait Guardrail: Send + Sync {
    fn name(&self) -> &'static str;

    fn check(&self, attempt: &Attempt, past: &[Past]) -> Result<(), String>;

    fn confirm(&self, _attempt: &Attempt) -> Option<String> {
        None
    }

    fn configure(&self, _config: &Value) {}

    fn widen(&self, _folder: &str, _files: &dyn Files) {}
}

pub trait Style: Send + Sync {
    fn name(&self) -> &'static str;

    fn description(&self) -> &'static str;

    fn instructions(&self) -> &'static str;

    fn reminder(&self) -> &'static str {
        ""
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Reading {
    pub turn: u64,
    pub context: u64,
    pub window: Option<u64>,
    pub input: u64,
    pub cached: u64,
    pub output: u64,
    pub cost: Option<f64>,
    pub credits: Option<f64>,
    pub elapsed_ms: u64,
}

pub trait Reminder: Send + Sync {
    fn name(&self) -> &'static str;

    fn begin(&self) {}

    fn configure(&self, _config: &Value) {}

    fn system(&self, _ctx: &ToolCtx, _main: bool) -> Option<String> {
        None
    }

    fn message(&self, _ctx: &ToolCtx, _first: bool) -> Option<String> {
        None
    }

    fn after(&self, _ctx: &ToolCtx, _past: &Past, _main: bool) -> Option<String> {
        None
    }

    fn output(&self, _ctx: &ToolCtx, _past: &Past, _text: &str, _main: bool) -> Option<String> {
        None
    }

    fn stopping(&self, _ctx: &ToolCtx, _answer: &str) -> Option<String> {
        None
    }

    fn stepped(&self, _reading: &Reading) -> Option<String> {
        None
    }

    fn waiting(&self, _ctx: &ToolCtx) -> bool {
        false
    }

    fn task(&self) -> Option<String> {
        None
    }
}
