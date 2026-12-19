use json::Value;

use crate::value::{object, string, text};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seat {
    pub holds: bool,
    pub level: String,
    pub shade: String,
}

impl Seat {
    pub(crate) fn value(&self) -> Value {
        object(vec![
            ("holds", Value::Bool(self.holds)),
            ("level", string(self.level.as_str())),
            ("shade", string(self.shade.as_str())),
        ])
    }

    pub(crate) fn read(value: &Value) -> Option<Seat> {
        value.as_object()?;
        Some(Seat {
            holds: value.get("holds") == Some(&Value::Bool(true)),
            level: text(value, "level").to_string(),
            shade: text(value, "shade").to_string(),
        })
    }
}
