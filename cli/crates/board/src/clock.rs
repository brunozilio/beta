use crate::value::{figure, object, set, text, within};
use json::Value;

pub const FIELD: &str = "clock";
const WORKED: &str = "worked";
const SINCE: &str = "since";
const LOST: &str = "lost";
const DUE: &str = "due";
const UNBILLED: &str = "unbilled";
const RUNNING: &str = "running";

pub fn first() -> Value {
    object(vec![(WORKED, figure(0))])
}

fn number(clock: &Value, name: &str) -> Option<f64> {
    clock.get(name).and_then(Value::as_f64)
}

fn dropped(clock: &mut Value, name: &str) {
    if let Value::Object(fields) = clock {
        fields.retain(|(each, _)| each != name);
    }
}

pub fn turned(card: &mut Value, state: &str, now: u64) {
    let from = text(card, "state").to_string();
    let fresh = text(card, "session").is_empty();
    let Some(clock) = within(card, FIELD) else {
        return;
    };
    if state != RUNNING {
        if let Some(since) = number(clock, SINCE) {
            let worked = number(clock, WORKED).unwrap_or(0.0) + (now as f64 - since).max(0.0);
            set(clock, WORKED, Value::Number(worked));
            dropped(clock, SINCE);
        }
        return;
    }
    let owing = clock.get(DUE) == Some(&Value::Bool(true));
    if owing && fresh && !matches!(from.as_str(), RUNNING | "waiting") {
        set(clock, UNBILLED, Value::Bool(true));
    }
    set(clock, DUE, Value::Bool(true));
    if clock.get(SINCE).is_none() {
        set(clock, SINCE, figure(now));
    }
}

pub fn billed(card: &mut Value) {
    if let Some(clock) = within(card, FIELD) {
        dropped(clock, DUE);
    }
}

pub fn woken(card: &mut Value) {
    if let Some(clock) = within(card, FIELD).filter(|clock| clock.get(SINCE).is_some()) {
        dropped(clock, SINCE);
        set(clock, LOST, Value::Bool(true));
    }
}

#[cfg(test)]
mod tests;
