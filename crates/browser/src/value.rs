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

pub fn number(value: f64) -> Value {
    Value::Number(value)
}

pub fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

pub fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value.get(key).and_then(Value::as_array).unwrap_or(&[])
}

pub fn is_true(value: &Value, key: &str) -> bool {
    matches!(value.get(key), Some(Value::Bool(true)))
}

pub fn whole(value: &Value, key: &str) -> Option<u64> {
    value
        .get(key)
        .and_then(Value::as_f64)
        .filter(|n| *n >= 0.0 && n.fract() == 0.0)
        .map(|n| n as u64)
}

pub fn set(target: &mut Value, key: &str, value: Value) {
    let Value::Object(fields) = target else {
        return;
    };
    match fields.iter_mut().find(|(name, _)| name == key) {
        Some(slot) => slot.1 = value,
        None => fields.push((key.to_string(), value)),
    }
}

pub fn take(target: &mut Value, key: &str) -> Option<Value> {
    let Value::Object(fields) = target else {
        return None;
    };
    let at = fields.iter().position(|(name, _)| name == key)?;
    Some(fields.remove(at).1)
}

pub fn text_result(text: impl Into<String>, is_error: bool) -> Value {
    object(vec![
        (
            "content",
            Value::Array(vec![object(vec![
                ("type", string("text")),
                ("text", string(text)),
            ])]),
        ),
        ("isError", Value::Bool(is_error)),
    ])
}

pub fn texts(answer: &Value) -> String {
    list(answer, "content")
        .iter()
        .filter(|part| text(part, "type") == "text")
        .map(|part| text(part, "text"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_are_set_replaced_and_taken() {
        let mut value = object(vec![("a", number(1.0))]);
        set(&mut value, "a", number(2.0));
        set(&mut value, "b", string("x"));
        assert_eq!(value.to_json(), r#"{"a":2,"b":"x"}"#);
        assert_eq!(take(&mut value, "b"), Some(string("x")));
        assert_eq!(take(&mut value, "b"), None);
        assert_eq!(whole(&value, "a"), Some(2));
    }

    #[test]
    fn a_text_result_reads_back_as_its_text() {
        let result = text_result("hi", true);
        assert_eq!(texts(&result), "hi");
        assert!(is_true(&result, "isError"));
    }
}
