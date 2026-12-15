use crate::call::{Call, call, definition};
use crate::host::Host;
use json::Value;
use sdk::fields::name;
use sdk::{Outcome, Status};

#[derive(Debug, Clone, PartialEq)]
pub struct Start {
    pub workflow: String,
    pub version: Option<u32>,
    pub run: Option<String>,
    pub input: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Started {
    pub run: String,
    pub outcome: Outcome,
}

pub struct Run<'a> {
    host: Host<'a>,
}

impl<'a> Run<'a> {
    pub fn new(host: Host<'a>) -> Self {
        Run { host }
    }

    pub fn start(&self, start: Start) -> Result<Started, String> {
        let run = match start.run {
            Some(run) => named(run, "the run id")?,
            None => self.host.random.uuid(),
        };
        let begin = Call::Start {
            workflow: named(start.workflow, "the workflow's name")?,
            version: start.version,
            input: start.input,
        };
        let outcome = call(&self.host, &run, begin, 0, None)?;
        Ok(Started { run, outcome })
    }

    pub fn resume(&self, run: &str) -> Result<Outcome, String> {
        call(&self.host, run, Call::Resume, 0, None)
    }

    pub fn signal(&self, run: &str, signal: &str, payload: Value) -> Result<Outcome, String> {
        let name = named(signal.to_string(), "the signal's name")?;
        call(&self.host, run, Call::Signal { name, payload }, 0, None)
    }

    pub fn cancel(&self, run: &str, reason: Option<String>) -> Result<Outcome, String> {
        call(&self.host, run, Call::Cancel { reason }, 0, None)
    }

    pub fn query(&self, run: &str) -> Result<Status, String> {
        let entries = self.host.journal.read(run)?;
        let def = definition(&self.host, run, &Call::Resume, &entries)?;
        runtime::status(def, &entries, run)
    }
}

fn named(text: String, what: &str) -> Result<String, String> {
    name(&Value::String(text), what)
}

#[cfg(test)]
mod tests;
