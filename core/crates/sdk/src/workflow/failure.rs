use crate::workflow::fields::{Fields, object, string};
use json::Value;

pub const ERROR: &str = "error";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub message: String,
    pub fatal: bool,
    pub kind: String,
}

impl Failure {
    pub fn new(message: impl Into<String>) -> Failure {
        Failure {
            message: message.into(),
            fatal: false,
            kind: ERROR.to_string(),
        }
    }

    pub fn fatal(message: impl Into<String>) -> Failure {
        Failure {
            fatal: true,
            ..Failure::new(message)
        }
    }

    pub fn of_kind(kind: &str, message: impl Into<String>) -> Failure {
        Failure {
            kind: kind.to_string(),
            ..Failure::new(message)
        }
    }

    pub fn from_json(value: &Value) -> Result<Failure, String> {
        read(value, "failure")
    }

    pub fn to_json(&self) -> Value {
        object(vec![
            ("message", string(&self.message)),
            ("fatal", Value::Bool(self.fatal)),
            ("kind", string(&self.kind)),
        ])
    }
}

pub(crate) fn read(value: &Value, what: &str) -> Result<Failure, String> {
    let fields = Fields::of(value, what, &["message", "fatal", "kind"])?;
    Ok(Failure {
        message: fields.text("message")?,
        fatal: fields.flag_or("fatal")?.unwrap_or(false),
        kind: fields.name_or("kind")?.unwrap_or_else(|| ERROR.to_string()),
    })
}

#[cfg(test)]
mod tests;
