use crate::failure::{Failure, read as failure};
use crate::fields::{Fields, object, signed, string, strings};
use json::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Completed(Value),
    Failed(Failure),
    Cancelled,
    Parked {
        wake: Option<i64>,
        signals: Vec<String>,
    },
}

const KEYS: [&str; 5] = ["status", "output", "failure", "wake", "signals"];

impl Outcome {
    pub fn to_json(&self) -> Value {
        match self {
            Outcome::Completed(output) => object(vec![
                ("status", string("completed")),
                ("output", output.clone()),
            ]),
            Outcome::Failed(failure) => object(vec![
                ("status", string("failed")),
                ("failure", failure.to_json()),
            ]),
            Outcome::Cancelled => object(vec![("status", string("cancelled"))]),
            Outcome::Parked { wake, signals } => object(vec![
                ("status", string("parked")),
                ("wake", wake.map_or(Value::Null, signed)),
                ("signals", strings(signals)),
            ]),
        }
    }

    pub fn from_json(value: &Value) -> Result<Outcome, String> {
        let fields = Fields::of(value, "outcome", &KEYS)?;
        let status = fields.name("status")?;
        let allowed: &[&str] = match status.as_str() {
            "completed" => &["status", "output"],
            "failed" => &["status", "failure"],
            "cancelled" => &["status"],
            "parked" => &["status", "wake", "signals"],
            _ => {
                return Err(format!(
                    "outcome.status must be completed, failed, cancelled or parked; {status} is not"
                ));
            }
        };
        let fields = Fields::of(value, &format!("outcome ({status})"), allowed)?;
        match status.as_str() {
            "completed" => {
                let output = fields.raw("output").cloned();
                let missing = || "outcome (completed) needs \"output\"; add it".to_string();
                Ok(Outcome::Completed(output.ok_or_else(missing)?))
            }
            "failed" => Ok(Outcome::Failed(failure(
                fields.required("failure")?,
                "outcome.failure",
            )?)),
            "cancelled" => Ok(Outcome::Cancelled),
            _ => {
                let wake = fields.optional("wake").map(|_| fields.time("wake"));
                let signals = match fields.optional("signals") {
                    Some(_) => fields.names("signals")?,
                    None => Vec::new(),
                };
                Ok(Outcome::Parked {
                    wake: wake.transpose()?,
                    signals,
                })
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Running,
    Parked,
    Compensating,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Waiting {
    Ready,
    Step,
    Timer(i64),
    Signal(String),
    Child(String),
    Join,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub node: String,
    pub visit: u32,
    pub attempt: u32,
    pub waiting: Waiting,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub run: String,
    pub workflow: String,
    pub version: u32,
    pub phase: Phase,
    pub state: Value,
    pub tokens: Vec<Token>,
    pub transitions: u64,
}

#[cfg(test)]
mod tests;
