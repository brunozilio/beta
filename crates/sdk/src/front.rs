use json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Task {
    Pending,
    Running,
    Finished,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Show<'a> {
    Text(&'a str),
    Thinking(&'a str),
    Call {
        name: &'a str,
        args: &'a Value,
        preview: Option<&'a str>,
    },
    Result {
        name: &'a str,
        ok: bool,
        text: &'a str,
        preview: Option<&'a str>,
    },
    Usage {
        input: u64,
        output: u64,
    },
    Note(&'a str),
    Tasks(&'a [(String, Task)]),
    AgentStart {
        agent: &'a str,
        label: &'a str,
        args: &'a Value,
    },
    AgentStep {
        label: &'a str,
        step: &'a str,
        tokens: u64,
    },
    AgentText {
        label: &'a str,
        text: &'a str,
    },
    AgentResult {
        label: &'a str,
        ok: bool,
        text: &'a str,
    },
    AgentDone {
        label: &'a str,
        ok: bool,
        text: &'a str,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Request<'a> {
    pub tool: &'a str,
    pub args: &'a Value,
    pub preview: Option<&'a str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Yes,
    Always,
    No,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question<'a> {
    pub text: &'a str,
    pub choices: &'a [(String, String)],
    pub multi: bool,
}

pub trait Front: Send + Sync {
    fn show(&self, event: &Show);

    fn approve(&self, request: &Request) -> Answer;

    fn ask(&self, question: &Question) -> Option<Vec<String>>;

    fn cancelled(&self) -> bool;

    fn stopped(&self, _label: &str) -> bool {
        false
    }
}
