use crate::value::{figure, object, set, string, text, within};
use json::Value;

const KEPT: usize = 20;
const BRIEF: f64 = 60_000.0;
const SHIPPED: &str = "done";

fn at(stay: &Value, name: &str) -> Option<f64> {
    stay.get(name).and_then(Value::as_f64)
}

fn entered(column: &str, now: u64) -> Value {
    object(vec![("column", string(column)), ("at", figure(now))])
}

pub fn first(column: &str, now: u64) -> Value {
    Value::Array(vec![entered(column, now)])
}

fn undone(stays: &mut Vec<Value>, (from, column): (&str, &str), now: u64) -> bool {
    let [.., before, open] = stays.as_mut_slice() else {
        return false;
    };
    let since = at(open, "at");
    let brief = since.is_some_and(|since| now as f64 - since < BRIEF);
    let back = text(open, "column") == from && text(before, "column") == column;
    if !brief || !back || at(before, "left") != since {
        return false;
    }
    if let Value::Object(fields) = before {
        fields.retain(|(name, _)| name != "left");
    }
    stays.pop();
    true
}

fn left(stays: &mut Vec<Value>, from: &str, now: u64) {
    let open = stays.last_mut().filter(|stay| stay.get("left").is_none());
    match open {
        Some(open) if text(open, "column") == from => set(open, "left", figure(now)),
        Some(_) => {
            stays.pop();
        }
        None => {}
    }
}

pub fn moved(card: &mut Value, column: &str, now: u64) {
    let from = text(card, "column").to_string();
    if from == column {
        return;
    }
    if card.get("stays").is_none_or(|stays| *stays == Value::Null) {
        set(card, "stays", Value::Array(Vec::new()));
    }
    let Some(Value::Array(stays)) = within(card, "stays") else {
        return;
    };
    if undone(stays, (&from, column), now) {
        return;
    }
    left(stays, &from, now);
    stays.push(entered(column, now));
    while stays.len() > KEPT {
        let shipped = text(&stays[0], "column") == SHIPPED;
        stays.remove(usize::from(shipped));
    }
}

#[cfg(test)]
mod tests;
