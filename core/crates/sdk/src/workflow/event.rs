mod read;
mod write;

use crate::workflow::failure::Failure;
use json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    Sleep,
    Retry,
    Timeout,
}

impl Cause {
    pub fn name(self) -> &'static str {
        match self {
            Cause::Sleep => "sleep",
            Cause::Retry => "retry",
            Cause::Timeout => "timeout",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    WorkflowStarted {
        name: String,
        version: u32,
        input: Value,
        given: Option<Value>,
    },
    StepScheduled {
        node: String,
        visit: u32,
        attempt: u32,
        key: String,
        input: Value,
    },
    StepCompleted {
        node: String,
        visit: u32,
        attempt: u32,
        output: Value,
    },
    StepFailed {
        node: String,
        visit: u32,
        attempt: u32,
        failure: Failure,
    },
    TimerScheduled {
        timer: String,
        node: String,
        visit: u32,
        cause: Cause,
        at: i64,
    },
    TimerFired {
        timer: String,
    },
    SignalReceived {
        name: String,
        payload: Value,
    },
    SignalTaken {
        name: String,
        node: String,
        visit: u32,
    },
    Transitioned {
        from: String,
        to: String,
    },
    BranchStarted {
        node: String,
        visit: u32,
        branch: String,
    },
    BranchJoined {
        node: String,
        visit: u32,
        branch: String,
    },
    ChildStarted {
        node: String,
        visit: u32,
        run: String,
        workflow: String,
        version: u32,
        input: Value,
    },
    ChildFinished {
        node: String,
        visit: u32,
        run: String,
        result: Result<Value, Failure>,
    },
    CompensationScheduled {
        node: String,
        visit: u32,
        undo: String,
        attempt: u32,
        key: String,
    },
    CompensationCompleted {
        node: String,
        visit: u32,
        undo: String,
        attempt: u32,
    },
    CompensationFailed {
        node: String,
        visit: u32,
        undo: String,
        attempt: u32,
        failure: Failure,
    },
    CancelRequested {
        reason: Option<String>,
    },
    WorkflowCompleted {
        output: Value,
    },
    WorkflowFailed {
        failure: Failure,
    },
    WorkflowCancelled,
}

pub const NAMES: [&str; 20] = [
    "WorkflowStarted",
    "StepScheduled",
    "StepCompleted",
    "StepFailed",
    "TimerScheduled",
    "TimerFired",
    "SignalReceived",
    "SignalTaken",
    "Transitioned",
    "BranchStarted",
    "BranchJoined",
    "ChildStarted",
    "ChildFinished",
    "CompensationScheduled",
    "CompensationCompleted",
    "CompensationFailed",
    "CancelRequested",
    "WorkflowCompleted",
    "WorkflowFailed",
    "WorkflowCancelled",
];

impl Event {
    pub fn name(&self) -> &'static str {
        let index = match self {
            Event::WorkflowStarted { .. } => 0,
            Event::StepScheduled { .. } => 1,
            Event::StepCompleted { .. } => 2,
            Event::StepFailed { .. } => 3,
            Event::TimerScheduled { .. } => 4,
            Event::TimerFired { .. } => 5,
            Event::SignalReceived { .. } => 6,
            Event::SignalTaken { .. } => 7,
            Event::Transitioned { .. } => 8,
            Event::BranchStarted { .. } => 9,
            Event::BranchJoined { .. } => 10,
            Event::ChildStarted { .. } => 11,
            Event::ChildFinished { .. } => 12,
            Event::CompensationScheduled { .. } => 13,
            Event::CompensationCompleted { .. } => 14,
            Event::CompensationFailed { .. } => 15,
            Event::CancelRequested { .. } => 16,
            Event::WorkflowCompleted { .. } => 17,
            Event::WorkflowFailed { .. } => 18,
            Event::WorkflowCancelled => 19,
        };
        NAMES[index]
    }

    pub fn ends(&self) -> bool {
        matches!(
            self,
            Event::WorkflowCompleted { .. }
                | Event::WorkflowFailed { .. }
                | Event::WorkflowCancelled
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub seq: u64,
    pub at: i64,
    pub event: Event,
}

#[cfg(test)]
mod tests;
