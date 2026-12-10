use crate::turn::Block;
use std::any::Any;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Unauthorized,
    TooLong,
    Overloaded,
    Provider,
    Network,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Unauthorized => "unauthorized",
            Kind::TooLong => "too_long",
            Kind::Overloaded => "overloaded",
            Kind::Provider => "provider",
            Kind::Network => "network",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub kind: Kind,
    pub message: String,
    pub retry_after_ms: Option<u64>,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(&self.message)
    }
}

impl From<String> for Refusal {
    fn from(message: String) -> Self {
        Refusal::new(Kind::Provider, message)
    }
}

impl Refusal {
    pub fn new(kind: Kind, message: impl Into<String>) -> Self {
        Refusal {
            kind,
            message: message.into(),
            retry_after_ms: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    EndTurn,
    ToolUse,
    MaxTokens,
    Refusal,
    PauseTurn,
}

impl StopReason {
    pub fn as_str(self) -> &'static str {
        match self {
            StopReason::EndTurn => "end_turn",
            StopReason::ToolUse => "tool_use",
            StopReason::MaxTokens => "max_tokens",
            StopReason::Refusal => "refusal",
            StopReason::PauseTurn => "pause_turn",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheWrites {
    pub short: u64,
    pub long: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modal {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Usage {
    pub input: Option<u64>,
    pub output: Option<u64>,
    pub cache_read: Option<u64>,
    pub cache_write: Option<u64>,
    pub searches: Option<u64>,
    pub cache_writes: Option<CacheWrites>,
    pub modalities: Vec<(String, Modal)>,
    pub credits: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Text(String),
    Thinking(String),
    Seal {
        payload: Option<String>,
        origin: Option<String>,
    },
    Break,
    Block(Block),
    ToolInput {
        name: String,
        piece: String,
    },
    Searching {
        id: String,
        query: String,
    },
    Searched {
        id: String,
        found: String,
    },
    Usage(Usage),
    Stop(StopReason),
    Served(String),
    Error(Refusal),
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Framing {
    Sse,
    Binary,
    Ndjson,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Frame {
    Sse {
        event: String,
        data: String,
    },
    Binary {
        headers: Vec<(String, String)>,
        payload: String,
    },
    Json(json::Value),
}

pub struct State(Box<dyn Any + Send>);

impl State {
    pub fn new<T: Any + Send>(value: T) -> Self {
        State(Box::new(value))
    }

    pub fn get_mut<T: Any + Send>(&mut self) -> Result<&mut T, String> {
        self.0.downcast_mut::<T>().ok_or_else(|| {
            "the stream state belongs to another provider; encode the turn again".to_string()
        })
    }
}

impl std::fmt::Debug for State {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("State")
    }
}

#[cfg(test)]
mod tests {
    use super::State;

    #[test]
    fn state_gives_back_only_the_type_it_holds() {
        let mut state = State::new(3_u32);
        assert_eq!(state.get_mut::<u32>().copied(), Ok(3));
        assert!(state.get_mut::<String>().is_err());
    }
}
