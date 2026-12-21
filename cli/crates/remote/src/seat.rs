use json::Value;

use crate::value::{object, string, text};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seat {
    pub holds: bool,
    pub echoes: bool,
    pub speaks: bool,
    pub thinks: bool,
    pub level: String,
    pub shade: String,
}

impl Seat {
    pub(crate) fn value(&self) -> Value {
        object(vec![
            ("holds", Value::Bool(self.holds)),
            ("echoes", Value::Bool(self.echoes)),
            ("speaks", Value::Bool(self.speaks)),
            ("thinks", Value::Bool(self.thinks)),
            ("level", string(self.level.as_str())),
            ("shade", string(self.shade.as_str())),
        ])
    }

    pub(crate) fn read(value: &Value) -> Option<Seat> {
        value.as_object()?;
        Some(Seat {
            holds: value.get("holds") == Some(&Value::Bool(true)),
            echoes: value.get("echoes") == Some(&Value::Bool(true)),
            speaks: value.get("speaks") == Some(&Value::Bool(true)),
            thinks: value.get("thinks") == Some(&Value::Bool(true)),
            level: text(value, "level").to_string(),
            shade: text(value, "shade").to_string(),
        })
    }
}
