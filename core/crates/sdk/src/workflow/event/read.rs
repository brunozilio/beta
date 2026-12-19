use super::{Cause, Entry, Event, NAMES};
use crate::workflow::failure::{Failure, read as failure};
use crate::workflow::fields::Fields;
use json::Value;

const ENTRY: [&str; 3] = ["seq", "at", "event"];

impl Entry {
    pub fn from_json(value: &Value) -> Result<Entry, String> {
        let fields = Fields::of(value, "entry", &ENTRY)?;
        let seq = fields.whole("seq")?;
        if seq == 0 {
            return Err("entry.seq must be at least 1; the first entry is 1".to_string());
        }
        let event = read(fields.required("event")?, &format!("entry {seq}"))?;
        Ok(Entry {
            seq,
            at: fields.time("at")?,
            event,
        })
    }
}

impl Event {
    pub fn from_json(value: &Value) -> Result<Event, String> {
        read(value, "event")
    }
}

fn keys(name: &str) -> &'static [&'static str] {
    match name {
        "WorkflowStarted" => &["type", "name", "version", "input", "given"],
        "StepScheduled" => &["type", "node", "visit", "attempt", "key", "input"],
        "StepCompleted" => &["type", "node", "visit", "attempt", "output"],
        "StepFailed" => &["type", "node", "visit", "attempt", "failure"],
        "TimerScheduled" => &["type", "timer", "node", "visit", "cause", "at"],
        "TimerFired" => &["type", "timer"],
        "SignalReceived" => &["type", "name", "payload"],
        "SignalTaken" => &["type", "name", "node", "visit"],
        "Transitioned" => &["type", "from", "to"],
        "BranchStarted" | "BranchJoined" => &["type", "node", "visit", "branch"],
        "ChildStarted" => &[
            "type", "node", "visit", "run", "workflow", "version", "input",
        ],
        "ChildFinished" => &["type", "node", "visit", "run", "output", "failure"],
        "CompensationScheduled" => &["type", "node", "visit", "undo", "attempt", "key"],
        "CompensationCompleted" => &["type", "node", "visit", "undo", "attempt"],
        "CompensationFailed" => &["type", "node", "visit", "undo", "attempt", "failure"],
        "CancelRequested" => &["type", "reason"],
        "WorkflowCompleted" => &["type", "output"],
        "WorkflowFailed" => &["type", "failure"],
        _ => &["type"],
    }
}

fn read(value: &Value, what: &str) -> Result<Event, String> {
    let name = value
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !NAMES.contains(&name) {
        let given = value.get("type").map(Value::to_json);
        let given = given.unwrap_or_else(|| "nothing".to_string());
        return Err(format!(
            "{what} has the type {given}; use one of: {}",
            NAMES.join(", ")
        ));
    }
    let fields = Fields::of(value, &format!("{what} ({name})"), keys(name))?;
    let read = Read(&fields);
    match name {
        "WorkflowStarted" => Ok(Event::WorkflowStarted {
            name: fields.name("name")?,
            version: read.positive("version")?,
            input: read.any("input")?,
            given: read.given()?,
        }),
        "StepScheduled" => Ok(Event::StepScheduled {
            node: fields.name("node")?,
            visit: read.positive("visit")?,
            attempt: read.positive("attempt")?,
            key: fields.name("key")?,
            input: read.any("input")?,
        }),
        "StepCompleted" => Ok(Event::StepCompleted {
            node: fields.name("node")?,
            visit: read.positive("visit")?,
            attempt: read.positive("attempt")?,
            output: read.any("output")?,
        }),
        "StepFailed" => Ok(Event::StepFailed {
            node: fields.name("node")?,
            visit: read.positive("visit")?,
            attempt: read.positive("attempt")?,
            failure: read.failure("failure")?,
        }),
        "TimerScheduled" => Ok(Event::TimerScheduled {
            timer: fields.name("timer")?,
            node: fields.name("node")?,
            visit: read.positive("visit")?,
            cause: read.cause()?,
            at: fields.time("at")?,
        }),
        "TimerFired" => Ok(Event::TimerFired {
            timer: fields.name("timer")?,
        }),
        _ => read.later(name),
    }
}

struct Read<'a>(&'a Fields<'a>);

impl Read<'_> {
    fn positive(&self, key: &str) -> Result<u32, String> {
        let count = self.0.count(key)?;
        if count == 0 {
            return Err(format!("{} must be at least 1", self.0.inner(key)));
        }
        Ok(count)
    }

    fn any(&self, key: &str) -> Result<Value, String> {
        let found = self.0.raw(key).cloned();
        found.ok_or_else(|| {
            format!(
                "{} needs \"{key}\"; add it, null when there is none",
                self.0.what()
            )
        })
    }

    fn given(&self) -> Result<Option<Value>, String> {
        let Some(given) = self.0.optional("given") else {
            return Ok(None);
        };
        let inner = Fields::of(given, &self.0.inner("given"), &["input"])?;
        let input = inner.raw("input").cloned();
        input.map(Some).ok_or_else(|| {
            format!(
                "{} needs \"input\", the input as the channel gave it",
                self.0.inner("given")
            )
        })
    }

    fn failure(&self, key: &str) -> Result<Failure, String> {
        failure(self.0.required(key)?, &self.0.inner(key))
    }

    fn cause(&self) -> Result<Cause, String> {
        let cause = self.0.name("cause")?;
        let known = [Cause::Sleep, Cause::Retry, Cause::Timeout];
        let found = known.into_iter().find(|each| each.name() == cause);
        found.ok_or_else(|| {
            format!(
                "{} must be sleep, retry or timeout; {cause} is not",
                self.0.inner("cause")
            )
        })
    }

    fn later(&self, name: &str) -> Result<Event, String> {
        let fields = self.0;
        match name {
            "SignalReceived" => Ok(Event::SignalReceived {
                name: fields.name("name")?,
                payload: self.any("payload")?,
            }),
            "SignalTaken" => Ok(Event::SignalTaken {
                name: fields.name("name")?,
                node: fields.name("node")?,
                visit: self.positive("visit")?,
            }),
            "Transitioned" => Ok(Event::Transitioned {
                from: fields.name("from")?,
                to: fields.name("to")?,
            }),
            "BranchStarted" => Ok(Event::BranchStarted {
                node: fields.name("node")?,
                visit: self.positive("visit")?,
                branch: fields.name("branch")?,
            }),
            "BranchJoined" => Ok(Event::BranchJoined {
                node: fields.name("node")?,
                visit: self.positive("visit")?,
                branch: fields.name("branch")?,
            }),
            "ChildStarted" => Ok(Event::ChildStarted {
                node: fields.name("node")?,
                visit: self.positive("visit")?,
                run: fields.name("run")?,
                workflow: fields.name("workflow")?,
                version: self.positive("version")?,
                input: self.any("input")?,
            }),
            "ChildFinished" => Ok(Event::ChildFinished {
                node: fields.name("node")?,
                visit: self.positive("visit")?,
                run: fields.name("run")?,
                result: self.result()?,
            }),
            _ => self.last(name),
        }
    }

    fn result(&self) -> Result<Result<Value, Failure>, String> {
        let fields = self.0;
        match (fields.raw("output"), fields.optional("failure")) {
            (Some(output), None) => Ok(Ok(output.clone())),
            (None, Some(_)) => Ok(Err(self.failure("failure")?)),
            _ => Err(format!(
                "{} needs exactly one of \"output\" and \"failure\"",
                fields.what()
            )),
        }
    }

    fn last(&self, name: &str) -> Result<Event, String> {
        let fields = self.0;
        match name {
            "CompensationScheduled" => Ok(Event::CompensationScheduled {
                node: fields.name("node")?,
                visit: self.positive("visit")?,
                undo: fields.name("undo")?,
                attempt: self.positive("attempt")?,
                key: fields.name("key")?,
            }),
            "CompensationCompleted" => Ok(Event::CompensationCompleted {
                node: fields.name("node")?,
                visit: self.positive("visit")?,
                undo: fields.name("undo")?,
                attempt: self.positive("attempt")?,
            }),
            "CompensationFailed" => Ok(Event::CompensationFailed {
                node: fields.name("node")?,
                visit: self.positive("visit")?,
                undo: fields.name("undo")?,
                attempt: self.positive("attempt")?,
                failure: self.failure("failure")?,
            }),
            "CancelRequested" => Ok(Event::CancelRequested {
                reason: fields.text_or("reason")?,
            }),
            "WorkflowCompleted" => Ok(Event::WorkflowCompleted {
                output: self.any("output")?,
            }),
            "WorkflowFailed" => Ok(Event::WorkflowFailed {
                failure: self.failure("failure")?,
            }),
            _ => Ok(Event::WorkflowCancelled),
        }
    }
}
