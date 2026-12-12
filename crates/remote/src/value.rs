use json::Value;

pub fn object(fields: Vec<(&str, Value)>) -> Value {
    Value::Object(
        fields
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

pub fn string(text: impl Into<String>) -> Value {
    Value::String(text.into())
}

pub fn number(value: u64) -> Value {
    Value::Number(value as f64)
}

pub fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

pub fn whole(value: &Value, key: &str) -> Option<u64> {
    let number = value.get(key)?.as_f64()?;
    (number >= 0.0 && number.fract() == 0.0 && number < 9e15).then_some(number as u64)
}

pub fn kind(value: &Value) -> &str {
    text(value, "type")
}

#[cfg(test)]
mod tests;
