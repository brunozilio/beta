use json::Value;

pub fn object(fields: Vec<(&str, Value)>) -> Value {
    let named = |(name, value): (&str, Value)| (name.to_string(), value);
    Value::Object(fields.into_iter().map(named).collect())
}

pub fn string(text: &str) -> Value {
    Value::String(text.to_string())
}

pub fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}
