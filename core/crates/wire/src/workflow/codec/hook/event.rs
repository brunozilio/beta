use crate::workflow::codec::Wire;
use json::Value;
use sdk::workflow::fields::{self, Fields, object, optional, signed, string, strings};
use sdk::workflow::hook::{Event, custom};
use sdk::workflow::{Diff, Failure, Outcome};

fn keys(name: &str) -> &'static [&'static str] {
    match name {
        "RunStart" => &["type", "input"],
        "PreStep" => &["type", "input", "state"],
        "PostStep" => &["type", "output"],
        "StepError" => &["type", "failure"],
        "Transition" => &["type", "from", "to", "diff"],
        "Parked" => &["type", "wake", "signals"],
        "Resumed" => &["type", "at"],
        "RunEnd" => &["type", "outcome"],
        _ => &["type", "input"],
    }
}

impl Wire for Event {
    fn put(&self) -> Value {
        let mut fields = vec![("type", string(self.name()))];
        fields.extend(match self {
            Event::RunStart { input } | Event::Custom { input, .. } => {
                vec![("input", input.clone())]
            }
            Event::PreStep { input, state } => {
                vec![("input", input.clone()), ("state", state.clone())]
            }
            Event::PostStep { output } => vec![("output", output.clone())],
            Event::StepError { failure } => vec![("failure", failure.to_json())],
            Event::Transition { from, to, diff } => vec![
                ("from", string(from)),
                ("to", string(to)),
                ("diff", diff.to_json()),
            ],
            Event::Parked { wake, signals } => vec![
                ("wake", optional(*wake, signed)),
                ("signals", strings(signals)),
            ],
            Event::Resumed { at } => vec![("at", signed(*at))],
            Event::RunEnd { outcome } => vec![("outcome", outcome.to_json())],
        });
        object(fields)
    }

    fn take(value: &Value) -> Result<Self, String> {
        let named = value.get("type").cloned().unwrap_or(Value::Null);
        let name = fields::name(&named, "hook event.type")?;
        let fields = Fields::of(value, &format!("hook event {name}"), keys(&name))?;
        let input = || fields.value("input");
        Ok(match name.as_str() {
            "RunStart" => Event::RunStart { input: input()? },
            "PreStep" => Event::PreStep {
                input: input()?,
                state: fields.value("state")?,
            },
            "PostStep" => Event::PostStep {
                output: fields.value("output")?,
            },
            "StepError" => Event::StepError {
                failure: Failure::from_json(fields.required("failure")?)?,
            },
            "Transition" => Event::Transition {
                from: fields.name("from")?,
                to: fields.name("to")?,
                diff: Diff::from_json(fields.required("diff")?)?,
            },
            "Parked" => Event::Parked {
                wake: fields.time_or("wake")?,
                signals: fields.names_or("signals")?,
            },
            "Resumed" => Event::Resumed {
                at: fields.time("at")?,
            },
            "RunEnd" => Event::RunEnd {
                outcome: Outcome::from_json(fields.required("outcome")?)?,
            },
            _ => custom(&name, input()?)?,
        })
    }
}
