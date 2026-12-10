mod parse;
mod run;

pub use parse::parse;
pub use run::{Event, Place, Said, answer, run};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    Prompt,
    BeforeTool,
    AfterTool,
    Stop,
}

impl When {
    pub fn name(self) -> &'static str {
        match self {
            When::Prompt => "prompt",
            When::BeforeTool => "before_tool",
            When::AfterTool => "after_tool",
            When::Stop => "stop",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Command(String),
    Agent { name: String, prompt: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hook {
    pub when: When,
    pub tool: Option<String>,
    pub action: Action,
    pub folder: Option<String>,
}

impl Hook {
    pub fn matches(&self, when: When, tool: Option<&str>) -> bool {
        self.when == when
            && self
                .tool
                .as_deref()
                .is_none_or(|wanted| Some(wanted) == tool)
    }
}
