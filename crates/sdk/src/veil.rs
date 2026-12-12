use json::Value;

pub const OPEN: char = '⟦';
pub const CLOSE: char = '⟧';

pub trait Veil: Send + Sync {
    fn hide(&self, text: &str) -> String;

    fn reveal(&self, text: &str) -> String;

    fn note(&self) -> Option<&str> {
        None
    }

    fn configure(&self, _config: &Value) {}
}

pub fn hide_value(veil: &dyn Veil, value: &Value) -> Value {
    walk(value, &|text| veil.hide(text))
}

pub fn reveal_value(veil: &dyn Veil, value: &Value) -> Value {
    walk(value, &|text| veil.reveal(text))
}

fn walk(value: &Value, change: &dyn Fn(&str) -> String) -> Value {
    match value {
        Value::String(text) => Value::String(change(text)),
        Value::Array(items) => Value::Array(items.iter().map(|item| walk(item, change)).collect()),
        Value::Object(pairs) => Value::Object(
            pairs
                .iter()
                .map(|(key, item)| (key.clone(), walk(item, change)))
                .collect(),
        ),
        other => other.clone(),
    }
}
