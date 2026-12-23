use crate::value::{figure, list, object, string};
use json::Value;

const ITEMS: &str = "items";

fn fields(card: &Value) -> &[(String, Value)] {
    match card {
        Value::Object(fields) => fields,
        _ => &[],
    }
}

pub fn patch(before: &Value, now: &Value) -> Value {
    let plain = |(name, _): &&(String, Value)| name != ITEMS;
    let changed = fields(now)
        .iter()
        .filter(plain)
        .filter(|(name, value)| before.get(name) != Some(value));
    let gone = fields(before)
        .iter()
        .filter(plain)
        .filter(|(name, _)| now.get(name).is_none());
    let (old, new) = (list(before, ITEMS), list(now, ITEMS));
    let moved = new.iter().enumerate();
    let moved = moved.filter(|(at, item)| old.get(*at) != Some(item));
    let moved = moved.map(|(at, item)| Value::Array(vec![figure(at as u64), item.clone()]));
    object(vec![
        ("set", Value::Object(changed.cloned().collect())),
        (
            "drop",
            Value::Array(gone.map(|(name, _)| string(name)).collect()),
        ),
        (ITEMS, Value::Array(moved.collect())),
        ("count", figure(new.len() as u64)),
    ])
}

#[cfg(test)]
mod tests;
