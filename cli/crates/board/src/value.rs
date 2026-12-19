use json::Value;

pub fn object(fields: Vec<(&str, Value)>) -> Value {
    let each = |(name, value): (&str, Value)| (name.to_string(), value);
    Value::Object(fields.into_iter().map(each).collect())
}

pub fn string(text: impl Into<String>) -> Value {
    Value::String(text.into())
}

pub fn figure(number: u64) -> Value {
    Value::Number(number as f64)
}

pub fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value.get(name).and_then(Value::as_str).unwrap_or("")
}

pub fn list<'a>(value: &'a Value, name: &str) -> &'a [Value] {
    let found = value.get(name).and_then(Value::as_array);
    found.unwrap_or_default()
}

pub fn whole(value: &Value, name: &str) -> Option<i64> {
    let number = match value.get(name)? {
        Value::Number(number) => *number,
        Value::String(text) => text.trim().parse().ok()?,
        _ => return None,
    };
    (number.fract() == 0.0 && number.abs() < 9.0e15).then_some(number as i64)
}

pub fn said(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_json(),
    }
}

pub fn holds(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(yes)) => *yes,
        Some(Value::Number(number)) => *number != 0.0,
        Some(Value::String(text)) => !text.is_empty(),
        Some(_) => true,
    }
}

pub fn set(value: &mut Value, name: &str, given: Value) {
    let Value::Object(fields) = value else {
        return;
    };
    match fields.iter_mut().find(|(each, _)| each == name) {
        Some((_, kept)) => *kept = given,
        None => fields.push((name.to_string(), given)),
    }
}

pub fn within<'a>(value: &'a mut Value, name: &str) -> Option<&'a mut Value> {
    let Value::Object(fields) = value else {
        return None;
    };
    let found = fields.iter_mut().find(|(each, _)| each == name);
    found.map(|(_, kept)| kept)
}

pub fn cut(text: &str, longest: usize) -> String {
    text.chars().take(longest).collect()
}

#[cfg(test)]
mod tests;
