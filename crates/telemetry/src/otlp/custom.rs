use super::{attribute, decimal, nanos, object, string, text};
use json::Value;
use sdk::Mark;

const LARGEST_INTEGER: f64 = 9_007_199_254_740_991.0;

fn integral(number: f64) -> bool {
    number.fract() == 0.0 && number.abs() <= LARGEST_INTEGER
}

pub(super) fn attributed(key: &str, value: &Value) -> Value {
    match value {
        Value::Bool(flag) => attribute(key, object(vec![("boolValue", Value::Bool(*flag))])),
        Value::Number(number) if integral(*number) => attribute(
            key,
            object(vec![("intValue", text(&format!("{number:.0}")))]),
        ),
        Value::Number(number) => decimal(key, *number),
        Value::String(said) => string(key, said),
        other => string(key, &other.to_json()),
    }
}

pub(super) fn attributes(given: &[(String, Value)]) -> Vec<Value> {
    given
        .iter()
        .map(|(key, value)| attributed(key, value))
        .collect()
}

pub(super) fn events(marks: &[Mark]) -> Value {
    let event = |mark: &Mark| {
        object(vec![
            ("timeUnixNano", nanos(mark.at_ms)),
            ("name", text(&mark.name)),
            ("attributes", Value::Array(attributes(&mark.attributes))),
        ])
    };
    Value::Array(marks.iter().map(event).collect())
}

#[cfg(test)]
mod tests;
