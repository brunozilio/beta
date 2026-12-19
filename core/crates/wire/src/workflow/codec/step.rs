use super::Wire;
use json::Value;
use sdk::workflow::StepCall;
use sdk::workflow::fields::{Fields, object, optional, string, unsigned};

const CALL: [&str; 12] = [
    "run", "workflow", "version", "node", "visit", "attempt", "key", "input", "state", "timeout",
    "trace", "span",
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
            ("trace", string(&self.trace)),
            ("span", string(&self.span)),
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
            trace: fields.id("trace")?,
            span: fields.id("span")?,
        })
    }
}
