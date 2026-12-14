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
    pub warning: Option<&'a str>,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Bypass,
    Manual,
    Change(String),
    Dismissed,
}

pub const BYPASS: &str = "Yes, and switch to bypass permissions for this session";

pub const MANUAL: &str = "Yes, manually approve edits";

fn reviewed(front: &(impl Front + ?Sized), plan: &str) -> Verdict {
    let choices = [BYPASS, MANUAL].map(|label| (label.to_string(), String::new()));
    let asked = Question {
        header: "Plan",
        text: plan,
        choices: &choices,
        multi: false,
    };
    let picked = front.ask(&[asked]).unwrap_or_default();
    match picked
        .first()
        .and_then(|each| each.first())
        .map(String::as_str)
    {
        Some(BYPASS) => Verdict::Bypass,
        Some(MANUAL) => Verdict::Manual,
        Some(typed) if !typed.trim().is_empty() => Verdict::Change(typed.trim().to_string()),
        _ => Verdict::Dismissed,
    }
}

fn joined(pages: &[(String, String)]) -> String {
    pages
        .iter()
        .map(|(name, text)| match name.is_empty() {
            true => text.clone(),
            false => format!("## {name}\n\n{text}"),
        })
        .collect::<Vec<_>>()
        .join("\n\n---\n\n")
}

pub trait Front: Send + Sync {
    fn show(&self, event: &Show);

    fn approve(&self, request: &Request) -> Answer;

    fn ask(&self, questions: &[Question]) -> Option<Vec<Vec<String>>>;

    fn review(&self, plan: &str) -> Verdict {
        reviewed(self, plan)
    }

    fn review_pages(&self, pages: &[(String, String)]) -> Verdict {
        self.review(&joined(pages))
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
}

#[cfg(test)]
mod tests;
