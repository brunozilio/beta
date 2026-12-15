use super::steps::{self, Call, Place, failure};
use builtin::workflows::{Ledger, Refused, Workflow};
use json::Value;
use std::io::Write;
use wire::peer::{Answer, Fault};

pub struct Channel<'a> {
    pub ledger: Ledger<'a>,
    pub workflows: &'a [&'a Workflow],
    pub place: Place<'a>,
}

fn text<'a>(params: &'a Value, key: &str) -> &'a str {
    params.get(key).and_then(Value::as_str).unwrap_or("")
}

fn conflict(message: String) -> Fault {
    Fault {
        message,
        data: Value::Object(vec![(
            "kind".to_string(),
            Value::String("conflict".to_string()),
        )]),
    }
}

pub fn said(ledger: &Ledger, run: &str, line: &str) {
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
    let _ = ledger.note(run, line);
}

impl Channel<'_> {
    pub fn serve(&self, method: &str, params: &Value) -> Answer {
        match method {
            "journal.read" => self
                .ledger
                .entries(text(params, "run"))
                .map(Value::Array)
                .map_err(Fault::from),
            "journal.append" => self.append(params),
            "step.run" => Ok(self.step(params)),
            other => Err(Fault::from(format!(
                "this channel does not answer {other}; it answers journal.read, journal.append and step.run"
            ))),
        }
    }

    fn append(&self, params: &Value) -> Answer {
        let expected = params
            .get("expected")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        let entries = params.get("entries").and_then(Value::as_array);
        let appended = self.ledger.append(
            text(params, "run"),
            expected as u64,
            entries.unwrap_or_default(),
        );
        match appended {
            Ok(()) => Ok(Value::Null),
            Err(Refused::Conflict(message)) => Err(conflict(message)),
            Err(Refused::Failed(message)) => Err(Fault::from(message)),
        }
    }

    fn step(&self, params: &Value) -> Value {
        let (workflow, node) = (text(params, "workflow"), text(params, "node"));
        let found = self.workflows.iter().find(|each| each.name == workflow);
        let Some(action) = found.and_then(|each| each.action(node)) else {
            return failure(
                &format!("the workflow {workflow} has no step {node}; add it to `steps`"),
                true,
            );
        };
        let attempt = params.get("attempt").and_then(Value::as_f64).unwrap_or(1.0);
        let run = text(params, "run");
        said(
            &self.ledger,
            run,
            &format!("step {node} (attempt {attempt})"),
        );
        let call = Call {
            run,
            node,
            input: params.get("input").unwrap_or(&Value::Null),
            state: params.get("state").unwrap_or(&Value::Null),
            timeout_ms: params
                .get("timeout")
                .and_then(Value::as_f64)
                .map(|ms| ms as u64),
        };
        let answer = steps::run(action, &self.place, &call);
        let ended = match answer.get("failure") {
            Some(failure) => format!("step {node} failed: {}", text(failure, "message")),
            None => format!("step {node} done"),
        };
        said(&self.ledger, run, &ended);
        answer
    }
}
