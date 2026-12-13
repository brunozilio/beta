use json::Value;
use sdk::front::{Question, Show, Task};

/// An owned copy of `sdk::front::Show`, so it can cross to the window's thread.
#[derive(Debug, Clone, PartialEq)]
pub enum Shown {
    Text(String),
    Thinking(String),
    Call {
        name: String,
        args: Value,
        preview: Option<String>,
    },
    Result {
        name: String,
        ok: bool,
        text: String,
        preview: Option<String>,
    },
    Usage {
        input: u64,
        output: u64,
    },
    Note(String),
    Running(String),
    Stage {
        skill: String,
        args: String,
    },
    Tasks(Vec<(String, Task)>),
    AgentStart {
        id: String,
        agent: String,
        label: String,
    },
    AgentStep {
        id: String,
        step: String,
        tokens: u64,
    },
    AgentText {
        id: String,
        text: String,
    },
    AgentDone {
        id: String,
        ok: bool,
        text: String,
    },
}

fn owned(text: Option<&str>) -> Option<String> {
    text.map(str::to_string)
}

impl From<&Show<'_>> for Shown {
    fn from(show: &Show) -> Self {
        match show {
            Show::Text(text) => Shown::Text((*text).to_string()),
            Show::Thinking(text) => Shown::Thinking((*text).to_string()),
            Show::Call {
                name,
                args,
                preview,
            } => Shown::Call {
                name: (*name).to_string(),
                args: (*args).clone(),
                preview: owned(*preview),
            },
            Show::Result {
                name,
                ok,
                text,
                preview,
            } => Shown::Result {
                name: (*name).to_string(),
                ok: *ok,
                text: (*text).to_string(),
                preview: owned(*preview),
            },
            Show::Usage { input, output } => Shown::Usage {
                input: *input,
                output: *output,
            },
            Show::Note(text) => Shown::Note((*text).to_string()),
            Show::Running(text) => Shown::Running((*text).to_string()),
            Show::Stage { skill, args } => Shown::Stage {
                skill: (*skill).to_string(),
                args: (*args).to_string(),
            },
            Show::Tasks(tasks) => Shown::Tasks(tasks.to_vec()),
            Show::AgentStart {
                id, agent, label, ..
            } => Shown::AgentStart {
                id: (*id).to_string(),
                agent: (*agent).to_string(),
                label: (*label).to_string(),
            },
            Show::AgentStep {
                id,
                tool,
                step,
                tokens,
                ..
            } => Shown::AgentStep {
                id: (*id).to_string(),
                step: format!("{tool} {step}").trim().to_string(),
                tokens: *tokens,
            },
            Show::AgentText { id, text } | Show::AgentResult { id, text, .. } => Shown::AgentText {
                id: (*id).to_string(),
                text: (*text).to_string(),
            },
            Show::AgentDone { id, ok, text, .. } => Shown::AgentDone {
                id: (*id).to_string(),
                ok: *ok,
                text: (*text).to_string(),
            },
        }
    }
}

/// An owned copy of one `AskUserQuestion` question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub header: String,
    pub text: String,
    pub choices: Vec<(String, String)>,
    pub multi: bool,
    pub secret: bool,
}

impl From<&Question<'_>> for Asked {
    fn from(question: &Question) -> Self {
        Asked {
            header: question.header.to_string(),
            text: question.text.to_string(),
            choices: question.choices.to_vec(),
            multi: question.multi,
            secret: false,
        }
    }
}

#[cfg(test)]
mod tests;
