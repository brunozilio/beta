use crate::{Block, Message, Usage};
use json::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum Work {
    Agent {
        name: String,
    },
    Chat {
        provider: String,
        model: String,
        served: Option<String>,
        input: u64,
        output: u64,
        usage: Box<Usage>,
        finish: Option<String>,
        max_tokens: u64,
        effort: String,
        cost: Option<f64>,
        refusal: Option<String>,
        retries: Vec<Retry>,
    },
    Tool {
        name: String,
        call: String,
    },
    Custom {
        name: String,
        attributes: Vec<(String, Value)>,
        events: Vec<Mark>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub at_ms: i64,
    pub name: String,
    pub attributes: Vec<(String, Value)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Retry {
    pub at_ms: i64,
    pub kind: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Content {
    Agent {
        prompt: String,
        answer: String,
    },
    Chat {
        system: Option<String>,
        messages: Vec<Message>,
        reply: Vec<Block>,
    },
    Tool {
        arguments: Value,
        result: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub trace: String,
    pub id: String,
    pub parent: String,
    pub conversation: String,
    pub task: Option<String>,
    pub work: Work,
    pub content: Option<Box<Content>>,
    pub start_ms: i64,
    pub end_ms: i64,
    pub error: Option<String>,
}

pub trait Tracer: Send + Sync {
    fn record(&self, span: Span);

    fn export(&self) -> Result<(), String>;
}
