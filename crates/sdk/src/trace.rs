use crate::Usage;

#[derive(Debug, Clone, PartialEq)]
pub enum Work {
    Agent {
        name: String,
    },
    Chat {
        provider: String,
        model: String,
        input: u64,
        output: u64,
        usage: Box<Usage>,
        finish: Option<String>,
    },
    Tool {
        name: String,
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
    pub start_ms: i64,
    pub end_ms: i64,
    pub error: Option<String>,
}

pub trait Tracer: Send + Sync {
    fn record(&self, span: Span);

    fn export(&self) -> Result<(), String>;
}
