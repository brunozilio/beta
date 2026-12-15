use super::Wire;
use super::fields::{Fields, object, optional, string, unsigned};
use json::Value;
use sdk::StepCall;

const CALL: [&str; 10] = [
    "run", "workflow", "version", "node", "visit", "attempt", "key", "input", "state", "timeout",
];

impl Wire for StepCall {
    fn put(&self) -> Value {
        object(vec![
            ("run", string(&self.run)),
            ("workflow", string(&self.workflow)),
            ("version", unsigned(u64::from(self.version))),
            ("node", string(&self.node)),
            ("visit", unsigned(u64::from(self.visit))),
            ("attempt", unsigned(u64::from(self.attempt))),
            ("key", string(&self.key)),
            ("input", self.input.clone()),
            ("state", self.state.clone()),
            ("timeout", optional(self.timeout, unsigned)),
        ])
    }

    fn take(value: &Value) -> Result<Self, String> {
        let fields = Fields::of(value, "step call", &CALL)?;
        Ok(StepCall {
            run: fields.name("run")?,
            workflow: fields.name("workflow")?,
            version: fields.count("version")?,
            node: fields.name("node")?,
            visit: fields.count("visit")?,
            attempt: fields.count("attempt")?,
            key: fields.name("key")?,
            input: fields.value("input")?,
            state: fields.value("state")?,
            timeout: fields.whole_or("timeout")?,
        })
    }
}
