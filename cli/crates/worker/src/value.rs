use json::Value;

pub fn text(value: &Value, name: &str) -> String {
    let found = value.get(name).and_then(Value::as_str);
    found.unwrap_or_default().to_string()
}

pub fn number(value: &Value, name: &str) -> u64 {
    let found = value.get(name).and_then(Value::as_f64);
    found.map_or(0, |found| found.max(0.0) as u64)
}

pub fn holds(value: &Value, name: &str) -> bool {
    value.get(name) == Some(&Value::Bool(true))
}

pub fn string(text: &str) -> Value {
    Value::String(text.to_string())
}

pub fn figure(number: u64) -> Value {
    Value::Number(number as f64)
}

pub fn object(fields: Vec<(&str, Value)>) -> Value {
    let each = |(name, value): (&str, Value)| (name.to_string(), value);
    Value::Object(fields.into_iter().map(each).collect())
}

pub fn texts(value: &Value, name: &str) -> Vec<String> {
    let list = value.get(name).and_then(Value::as_array);
    let each = list.unwrap_or_default().iter();
    each.filter_map(|each| each.as_str().map(str::to_string))
        .collect()
}
