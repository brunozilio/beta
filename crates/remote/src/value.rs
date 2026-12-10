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

pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        if chars.next() == Some('[') {
            for end in chars.by_ref() {
                if end.is_ascii_alphabetic() {
                    break;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_codes_are_removed_from_text() {
        assert_eq!(plain("\u{1b}[2mdim\u{1b}[0m text"), "dim text");
    }

    #[test]
    fn only_whole_non_negative_numbers_are_ids() {
        let value = json::parse(r#"{"a":3,"b":-1,"c":1.5,"d":"4"}"#).unwrap();
        assert_eq!(whole(&value, "a"), Some(3));
        assert_eq!(whole(&value, "b"), None);
        assert_eq!(whole(&value, "c"), None);
        assert_eq!(whole(&value, "d"), None);
    }
}
