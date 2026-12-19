use super::{LARGEST, LIST_LIMIT, NAME_LIMIT, TEXT_LIMIT};
use crate::workflow::policy::duration;
use json::Value;

pub fn list<'a>(value: &'a Value, what: &str) -> Result<&'a [Value], String> {
    let items = value
        .as_array()
        .ok_or_else(|| format!("{what} must be a list; write it as [ ... ]"))?;
    if items.len() > LIST_LIMIT {
        return Err(format!(
            "{what} holds {} items, more than {LIST_LIMIT}; send fewer",
            items.len()
        ));
    }
    Ok(items)
}

pub fn text(value: &Value, what: &str) -> Result<String, String> {
    let written = value
        .as_str()
        .ok_or_else(|| format!("{what} must be a string; write it between quotes"))?;
    if written.len() > TEXT_LIMIT {
        return Err(format!(
            "{what} is {} bytes, longer than {TEXT_LIMIT}; shorten it",
            written.len()
        ));
    }
    Ok(written.to_string())
}

pub fn id(value: &Value, what: &str) -> Result<String, String> {
    let written = text(value, what)?;
    if written.len() > NAME_LIMIT {
        return Err(format!(
            "{what} is {} bytes, longer than {NAME_LIMIT}; shorten it",
            written.len()
        ));
    }
    if written.chars().any(char::is_control) {
        return Err(format!(
            "{what} holds a control character; use printable characters only"
        ));
    }
    Ok(written)
}

pub fn name(value: &Value, what: &str) -> Result<String, String> {
    let written = id(value, what)?;
    if written.trim().is_empty() {
        return Err(format!("{what} must not be empty; give it a name"));
    }
    Ok(written)
}

pub fn number(value: &Value, what: &str) -> Result<f64, String> {
    match value.as_f64() {
        Some(number) if number.is_finite() => Ok(number),
        _ => Err(format!("{what} must be a number")),
    }
}

pub fn whole(value: &Value, what: &str) -> Result<u64, String> {
    let number = number(value, what)?;
    if number < 0.0 || number.fract() != 0.0 || number > LARGEST as f64 {
        return Err(format!(
            "{what} must be a whole number from 0 to {LARGEST}; {number} is not"
        ));
    }
    Ok(number as u64)
}

pub fn count(value: &Value, what: &str) -> Result<u32, String> {
    let whole = whole(value, what)?;
    u32::try_from(whole).map_err(|_| format!("{what} must be at most {}", u32::MAX))
}

pub fn time(value: &Value, what: &str) -> Result<i64, String> {
    let number = number(value, what)?;
    if number.fract() != 0.0 || number.abs() > LARGEST as f64 {
        return Err(format!(
            "{what} must be a time in whole milliseconds since 1970; {number} is not"
        ));
    }
    Ok(number as i64)
}

pub fn flag(value: &Value, what: &str) -> Result<bool, String> {
    match value {
        Value::Bool(flag) => Ok(*flag),
        _ => Err(format!("{what} must be true or false")),
    }
}

pub fn span(value: &Value, what: &str) -> Result<u64, String> {
    match value {
        Value::String(written) => duration(written).map_err(|error| format!("{what}: {error}")),
        _ => whole(value, what).map_err(|_| {
            format!("{what} must be milliseconds or a duration such as \"500ms\", \"30s\", \"5m\", \"2h\" or \"7d\"")
        }),
    }
}
