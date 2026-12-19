use crate::workflow::call::{Call, definition};
use crate::workflow::carry::{carried, outside, record};
use crate::workflow::host::Host;
use crate::workflow::notes;
use json::Value;
use sdk::workflow::fields::name;
use sdk::workflow::{Event, Outcome, Status};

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
        if !self.host.carrying.claim(&run) {
            return Err(notes::busy(&run));
        }
        let outcome = carried(&self.host, &run, begin, 0, None)?;
        Ok(Started { run, outcome })
    }

    pub fn resume(&self, run: &str) -> Result<Option<Outcome>, String> {
        outside(&self.host, run, Call::Resume, false)
    }

    pub fn signal(
        &self,
        run: &str,
        signal: &str,
        payload: Value,
    ) -> Result<Option<Outcome>, String> {
        let name = named(signal.to_string(), "the signal's name")?;
        record(&self.host, run, &Event::SignalReceived { name, payload })?;
        outside(&self.host, run, Call::Signal, false)
    }

    pub fn cancel(&self, run: &str, reason: Option<String>) -> Result<Option<Outcome>, String> {
        record(&self.host, run, &Event::CancelRequested { reason })?;
        outside(&self.host, run, Call::Cancel, true)
    }

    pub fn query(&self, run: &str) -> Result<Status, String> {
        let entries = self.host.journal.read(run)?;
        let def = definition(&self.host, run, &Call::Resume, &entries)?;
        runtime::workflow::status(def, &entries, run)
    }
}

fn named(text: String, what: &str) -> Result<String, String> {
    name(&Value::String(text), what)
}

#[cfg(test)]
mod tests;
