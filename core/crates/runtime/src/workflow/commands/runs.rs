use json::Value;
use sdk::workflow::{Cause, Event, Failure, Retry};

#[derive(Debug, Clone, PartialEq)]
pub struct StepRun {
    pub node: String,
    pub visit: u32,
    pub attempt: u32,
    pub key: String,
    pub input: Value,
    pub timeout: Option<u64>,
    pub scheduled: bool,
}

impl StepRun {
    pub fn schedule(&self, input: Value) -> Event {
        Event::StepScheduled {
            node: self.node.clone(),
            visit: self.visit,
            attempt: self.attempt,
            key: self.key.clone(),
            input,
        }
    }

    pub fn finish(&self, result: Result<Value, Failure>) -> Event {
        let (node, visit, attempt) = (self.node.clone(), self.visit, self.attempt);
        match result {
            Ok(output) => Event::StepCompleted {
                node,
                visit,
                attempt,
                output,
            },
            Err(failure) => Event::StepFailed {
                node,
                visit,
                attempt,
                failure,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Backoff {
    pub timer: String,
    pub node: String,
    pub visit: u32,
    pub failed: u32,
    pub retry: Retry,
}

impl Backoff {
    pub fn delay(&self, draw: f64) -> u64 {
        self.retry.delay(self.failed, draw)
    }

    pub fn schedule(&self, draw: f64, now: i64) -> Event {
        Event::TimerScheduled {
            timer: self.timer.clone(),
            node: self.node.clone(),
            visit: self.visit,
            cause: Cause::Retry,
            at: now.saturating_add_unsigned(self.delay(draw)),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChildRun {
    pub node: String,
    pub visit: u32,
    pub run: String,
    pub workflow: String,
    pub version: u32,
    pub input: Value,
}

impl ChildRun {
    pub fn start(&self) -> Event {
        Event::ChildStarted {
            node: self.node.clone(),
            visit: self.visit,
            run: self.run.clone(),
            workflow: self.workflow.clone(),
            version: self.version,
            input: self.input.clone(),
        }
    }

    pub fn finish(&self, result: Result<Value, Failure>) -> Event {
        Event::ChildFinished {
            node: self.node.clone(),
            visit: self.visit,
            run: self.run.clone(),
            result,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UndoRun {
    pub node: String,
    pub visit: u32,
    pub undo: String,
    pub attempt: u32,
    pub key: String,
    pub input: Value,
    pub timeout: Option<u64>,
    pub scheduled: bool,
}

impl UndoRun {
    pub fn schedule(&self) -> Event {
        Event::CompensationScheduled {
            node: self.node.clone(),
            visit: self.visit,
            undo: self.undo.clone(),
            attempt: self.attempt,
            key: self.key.clone(),
        }
    }

    pub fn finish(&self, result: Result<Value, Failure>) -> Event {
        let (node, visit, undo, attempt) = (
            self.node.clone(),
            self.visit,
            self.undo.clone(),
            self.attempt,
        );
        match result {
            Ok(_) => Event::CompensationCompleted {
                node,
                visit,
                undo,
                attempt,
            },
            Err(failure) => Event::CompensationFailed {
                node,
                visit,
                undo,
                attempt,
                failure,
            },
        }
    }
}
