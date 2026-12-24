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
        id: &'a str,
        name: &'a str,
        args: &'a Value,
        preview: Option<&'a str>,
    },
    Result {
        id: &'a str,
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
    Running(&'a str),
    Stage {
        skill: &'a str,
        args: &'a str,
    },
    Tasks(&'a [(String, Task)]),
    AgentStart {
        id: &'a str,
        agent: &'a str,
        label: &'a str,
        args: &'a Value,
    },
    AgentStep {
        id: &'a str,
        label: &'a str,
        tool: &'a str,
        step: &'a str,
        tokens: u64,
    },
    AgentText {
        id: &'a str,
        text: &'a str,
    },
    AgentResult {
        id: &'a str,
        ok: bool,
        text: &'a str,
    },
    AgentDone {
        id: &'a str,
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
    pub reason: Option<&'a str>,
    pub from: Option<&'a str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question<'a> {
    pub header: &'a str,
    pub text: &'a str,
    pub choices: &'a [(String, String)],
    pub multi: bool,
}

pub trait Front: Send + Sync {
    fn show(&self, event: &Show);

    fn approve(&self, request: &Request) -> Answer;

    fn ask(&self, questions: &[Question]) -> Option<Vec<Vec<String>>>;

    fn ask_from(&self, _tool: &str, questions: &[Question]) -> Option<Vec<Vec<String>>> {
        self.ask(questions)
    }

    fn cancelled(&self) -> bool;

    fn attended(&self) -> bool {
        true
    }

    fn stopped(&self, _id: &str) -> bool {
        false
    }

    fn heard(&self, _id: &str) -> Option<String> {
        None
    }

    fn within(&self, _id: &str, _event: &Show) {}
}
