use super::Wire;
use json::Value;
use std::sync::{Mutex, PoisonError};

#[derive(Default)]
pub struct Fields(Vec<(String, Value)>);

impl Fields {
    pub fn new() -> Fields {
        Fields(Vec::new())
    }

    pub fn with<T: Wire>(mut self, name: &str, value: &T) -> Fields {
        self.0.push((name.to_string(), value.put()));
        self
    }

    pub fn value(mut self, name: &str, value: Value) -> Fields {
        self.0.push((name.to_string(), value));
        self
    }

    pub fn done(self) -> Value {
        Value::Object(self.0)
    }
}

pub fn field<'a>(value: &'a Value, name: &str) -> &'a Value {
    static NULL: Value = Value::Null;
    value.get(name).unwrap_or(&NULL)
}

pub fn get<T: Wire>(value: &Value, name: &str) -> Result<T, String> {
    T::take(field(value, name)).map_err(|error| format!("{name}: {error}"))
}

pub fn text(value: &Value) -> Result<&str, String> {
    value.as_str().ok_or_else(|| "expected text".to_string())
}

pub fn list(value: &Value) -> Result<&[Value], String> {
    value
        .as_array()
        .ok_or_else(|| "expected a list".to_string())
}

pub fn pairs(pairs: &[(String, String)]) -> Value {
    Value::Array(
        pairs
            .iter()
            .map(|(name, value)| {
                Value::Array(vec![
                    Value::String(name.clone()),
                    Value::String(value.clone()),
                ])
            })
            .collect(),
    )
}

pub fn pairs_of(value: &Value) -> Result<Vec<(String, String)>, String> {
    let pair = |item: &Value| match item.as_array() {
        Some([name, value]) => Ok((text(name)?.to_string(), text(value)?.to_string())),
        _ => Err("expected a pair of texts".to_string()),
    };
    list(value)?.iter().map(pair).collect()
}

pub fn interned(text: &str) -> &'static str {
    static KNOWN: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(found) = known.iter().find(|each| **each == text) {
        return found;
    }
    let kept: &'static str = text.to_string().leak();
    known.push(kept);
    kept
}

pub fn static_text(value: &Value) -> Result<&'static str, String> {
    text(value).map(interned)
}

pub fn static_pairs(value: &Value) -> Result<Vec<(&'static str, &'static str)>, String> {
    let pairs = pairs_of(value)?;
    Ok(pairs
        .iter()
        .map(|(name, value)| (interned(name), interned(value)))
        .collect())
}

pub fn put_static_pairs(pairs: &[(&'static str, &'static str)]) -> Value {
    let owned: Vec<(String, String)> = pairs
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    self::pairs(&owned)
}

pub fn static_texts(value: &Value) -> Result<Vec<&'static str>, String> {
    list(value)?.iter().map(static_text).collect()
}

pub fn put_static_texts(texts: &[&'static str]) -> Value {
    Value::Array(
        texts
            .iter()
            .map(|each| Value::String(each.to_string()))
            .collect(),
    )
}
