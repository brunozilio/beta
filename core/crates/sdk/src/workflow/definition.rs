pub mod json;

use crate::workflow::expr::Condition;
use crate::workflow::policy::Policy;

pub const MAX_TRANSITIONS: u64 = 1000;

#[derive(Debug, Clone, PartialEq)]
pub struct Definition {
    pub name: String,
    pub version: u32,
    pub start: String,
    pub nodes: Vec<Node>,
    pub max_transitions: u64,
}

impl Definition {
    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub id: String,
    pub kind: Kind,
    pub next: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Step {
        policy: Policy,
        undo: Option<String>,
        on_error: Option<String>,
    },
    Parallel {
        branches: Vec<String>,
        join: Join,
    },
    Branch {
        cases: Vec<Case>,
        otherwise: Option<String>,
    },
    Sleep {
        duration: u64,
    },
    Until {
        at: At,
    },
    Signal {
        name: String,
        timeout: Option<u64>,
    },
    Sub {
        workflow: String,
        version: u32,
        on_error: Option<String>,
    },
}

impl Kind {
    pub fn step() -> Kind {
        Kind::Step {
            policy: Policy::default(),
            undo: None,
            on_error: None,
        }
    }

    pub fn on_error(&self) -> Option<&String> {
        match self {
            Kind::Step { on_error, .. } | Kind::Sub { on_error, .. } => on_error.as_ref(),
            _ => None,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Kind::Step { .. } => "step",
            Kind::Parallel { .. } => "parallel",
            Kind::Branch { .. } => "branch",
            Kind::Sleep { .. } => "sleep",
            Kind::Until { .. } => "until",
            Kind::Signal { .. } => "signal",
            Kind::Sub { .. } => "sub",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Case {
    pub when: Condition,
    pub to: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Join {
    All,
    Any,
    Count(u32),
}

impl Join {
    pub fn holds(self, joined: usize, branches: usize) -> bool {
        match self {
            Join::All => joined >= branches,
            Join::Any => joined >= 1,
            Join::Count(wanted) => joined >= usize::try_from(wanted).unwrap_or(usize::MAX),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum At {
    Time(i64),
    Path(String),
}

#[cfg(test)]
mod tests;
