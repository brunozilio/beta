use super::{Entry, Event};
use crate::workflow::fields::{object, signed, string, unsigned};
use json::Value;

impl Entry {
    pub fn to_json(&self) -> Value {
        object(vec![
            ("seq", unsigned(self.seq)),
            ("at", signed(self.at)),
            ("event", self.event.to_json()),
        ])
    }
}

impl Event {
    pub fn to_json(&self) -> Value {
        let mut fields = vec![("type", string(self.name()))];
        fields.extend(self.fields());
        object(fields)
    }

    fn fields(&self) -> Vec<(&'static str, Value)> {
        match self {
            Event::WorkflowStarted {
                name,
                version,
                input,
                given,
            } => started(name, *version, input, given.as_ref()),
            Event::StepScheduled {
                node,
                visit,
                attempt,
                key,
                input,
            } => vec![
                ("node", string(node)),
                ("visit", count(*visit)),
                ("attempt", count(*attempt)),
                ("key", string(key)),
                ("input", input.clone()),
            ],
            Event::StepCompleted {
                node,
                visit,
                attempt,
                output,
            } => vec![
                ("node", string(node)),
                ("visit", count(*visit)),
                ("attempt", count(*attempt)),
                ("output", output.clone()),
            ],
            Event::StepFailed {
                node,
                visit,
                attempt,
                failure,
            } => vec![
                ("node", string(node)),
                ("visit", count(*visit)),
                ("attempt", count(*attempt)),
                ("failure", failure.to_json()),
            ],
            Event::TimerScheduled {
                timer,
                node,
                visit,
                cause,
                at,
            } => vec![
                ("timer", string(timer)),
                ("node", string(node)),
                ("visit", count(*visit)),
                ("cause", string(cause.name())),
                ("at", signed(*at)),
            ],
            _ => self.later_fields(),
        }
    }

    fn later_fields(&self) -> Vec<(&'static str, Value)> {
        match self {
            Event::TimerFired { timer } => vec![("timer", string(timer))],
            Event::SignalReceived { name, payload } => {
                vec![("name", string(name)), ("payload", payload.clone())]
            }
            Event::SignalTaken { name, node, visit } => vec![
                ("name", string(name)),
                ("node", string(node)),
                ("visit", count(*visit)),
            ],
            Event::Transitioned { from, to } => vec![("from", string(from)), ("to", string(to))],
            Event::BranchStarted {
                node,
                visit,
                branch,
            }
            | Event::BranchJoined {
                node,
                visit,
                branch,
            } => vec![
                ("node", string(node)),
                ("visit", count(*visit)),
                ("branch", string(branch)),
            ],
            Event::ChildStarted {
                node,
                visit,
                run,
                workflow,
                version,
                input,
            } => vec![
                ("node", string(node)),
                ("visit", count(*visit)),
                ("run", string(run)),
                ("workflow", string(workflow)),
                ("version", count(*version)),
                ("input", input.clone()),
            ],
            Event::ChildFinished {
                node,
                visit,
                run,
                result,
            } => {
                let mut fields = vec![
                    ("node", string(node)),
                    ("visit", count(*visit)),
                    ("run", string(run)),
                ];
                fields.push(match result {
                    Ok(output) => ("output", output.clone()),
                    Err(failure) => ("failure", failure.to_json()),
                });
                fields
            }
            _ => self.last_fields(),
        }
    }

    fn last_fields(&self) -> Vec<(&'static str, Value)> {
        match self {
            Event::CompensationScheduled {
                node,
                visit,
                undo,
                attempt,
                key,
            } => {
                let mut fields = undoing(node, *visit, undo, *attempt);
                fields.push(("key", string(key)));
                fields
            }
            Event::CompensationCompleted {
                node,
                visit,
                undo,
                attempt,
            } => undoing(node, *visit, undo, *attempt),
            Event::CompensationFailed {
                node,
                visit,
                undo,
                attempt,
                failure,
            } => {
                let mut fields = undoing(node, *visit, undo, *attempt);
                fields.push(("failure", failure.to_json()));
                fields
            }
            Event::CancelRequested { reason } => {
                let reason = reason.as_deref().map(|reason| ("reason", string(reason)));
                reason.into_iter().collect()
            }
            Event::WorkflowCompleted { output } => vec![("output", output.clone())],
            Event::WorkflowFailed { failure } => vec![("failure", failure.to_json())],
            _ => Vec::new(),
        }
    }
}

fn undoing(node: &str, visit: u32, undo: &str, attempt: u32) -> Vec<(&'static str, Value)> {
    vec![
        ("node", string(node)),
        ("visit", count(visit)),
        ("undo", string(undo)),
        ("attempt", count(attempt)),
    ]
}

fn count(number: u32) -> Value {
    unsigned(u64::from(number))
}

fn started(
    name: &str,
    version: u32,
    input: &Value,
    given: Option<&Value>,
) -> Vec<(&'static str, Value)> {
    let mut fields = vec![
        ("name", string(name)),
        ("version", count(version)),
        ("input", input.clone()),
    ];
    let given = given.map(|given| ("given", object(vec![("input", given.clone())])));
    fields.extend(given);
    fields
}
