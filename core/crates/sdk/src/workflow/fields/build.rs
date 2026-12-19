use json::Value;

pub fn object(fields: Vec<(&str, Value)>) -> Value {
    let owned = fields
        .into_iter()
        .map(|(key, value)| (key.to_string(), value));
    Value::Object(owned.collect())
}

pub fn string(text: &str) -> Value {
    Value::String(text.to_string())
}

pub fn unsigned(number: u64) -> Value {
    Value::Number(number as f64)
}

pub fn signed(number: i64) -> Value {
    Value::Number(number as f64)
}

pub fn strings(items: &[String]) -> Value {
    Value::Array(items.iter().map(|item| string(item)).collect())
}

pub fn optional<T>(value: Option<T>, put: impl Fn(T) -> Value) -> Value {
    value.map_or(Value::Null, put)
}
