use json::Value;

pub trait Agent: Send + Sync {
    fn name(&self) -> &'static str;

    fn description(&self) -> &'static str;

    fn instructions(&self) -> &'static str;

    fn tools(&self) -> Option<&'static [&'static str]> {
        None
    }

    fn read_only(&self) -> bool {
        false
    }
}

pub trait Skill: Send + Sync {
    fn name(&self) -> &'static str;

    fn description(&self) -> &'static str;

    fn instructions(&self) -> &'static str;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Attempt<'a> {
    pub tool: &'a str,
    pub args: &'a Value,
    pub read_only: bool,
    pub edits: bool,
    pub paths: &'a [String],
    pub root: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Ask,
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
}
