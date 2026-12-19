use crate::workflow::diff::Diff;
use crate::workflow::failure::Failure;
use crate::workflow::outcome::Outcome;
use json::Value;

pub const BUILT_IN: [&str; 8] = [
    "RunStart",
    "PreStep",
    "PostStep",
    "StepError",
    "Transition",
    "Parked",
    "Resumed",
    "RunEnd",
];

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    RunStart {
        input: Value,
    },
    PreStep {
        input: Value,
        state: Value,
    },
    PostStep {
        output: Value,
    },
    StepError {
        failure: Failure,
    },
    Transition {
        from: String,
        to: String,
        diff: Diff,
    },
    Parked {
        wake: Option<i64>,
        signals: Vec<String>,
    },
    Resumed {
        at: i64,
    },
    RunEnd {
        outcome: Outcome,
    },
    Custom {
        name: String,
        input: Value,
    },
}

impl Event {
    pub fn name(&self) -> &str {
        match self {
            Event::RunStart { .. } => BUILT_IN[0],
            Event::PreStep { .. } => BUILT_IN[1],
            Event::PostStep { .. } => BUILT_IN[2],
            Event::StepError { .. } => BUILT_IN[3],
            Event::Transition { .. } => BUILT_IN[4],
            Event::Parked { .. } => BUILT_IN[5],
            Event::Resumed { .. } => BUILT_IN[6],
            Event::RunEnd { .. } => BUILT_IN[7],
            Event::Custom { name, .. } => name,
        }
    }
}

pub fn custom(name: &str, input: Value) -> Result<Event, String> {
    if name.trim().is_empty() {
        return Err("an event needs a name; name the channel's own event".to_string());
    }
    if BUILT_IN.contains(&name) {
        return Err(format!(
            "{name} is an event the core fires itself; fire an event of the channel's own under another name"
        ));
    }
    Ok(Event::Custom {
        name: name.to_string(),
        input,
    })
}

#[cfg(test)]
mod tests;
