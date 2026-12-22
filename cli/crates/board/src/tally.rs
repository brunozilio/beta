use crate::background::{read, reads};
use crate::card::Card;
use crate::clock;
use crate::exits;
use crate::tested;
use crate::value::{holds, list, object, said, set, string, text};
use json::Value;

const SESSIONS: usize = 40;
const FIGURES: [&str; 3] = ["input", "output", "cost"];

fn figure(value: Option<&Value>) -> f64 {
    let found = value.and_then(Value::as_f64).unwrap_or(0.0);
    if found.is_finite() && found > 0.0 {
        found
    } else {
        0.0
    }
}

fn counted(value: &Value, name: &str) -> f64 {
    figure(value.get(name))
}

fn session(id: &str, usage: &Value) -> Value {
    let mut fields = vec![("id", string(id))];
    fields.extend(FIGURES.map(|name| (name, Value::Number(counted(usage, name)))));
    object(fields)
}

fn merged(older: &Value, newer: &Value) -> Value {
    let mut fields = vec![("id", string(text(newer, "id")))];
    let sum = |name| Value::Number(counted(older, name) + counted(newer, name));
    fields.extend(FIGURES.map(|name| (name, sum(name))));
    object(fields)
}

fn spent(card: &mut Card, event: &Value, whole: bool) {
    let usage = event.get("usage").cloned().unwrap_or(Value::Null);
    let id = said(event.get("session"));
    let before = card.0.get("spent").cloned().unwrap_or(Value::Null);
    let mut sessions: Vec<Value> = list(&before, "sessions").to_vec();
    let known = sessions.iter().position(|each| text(each, "id") == id);
    let known = known.map(|at| sessions.remove(at));
    let now = session(&id, &usage);
    sessions.push(match known.filter(|_| !whole) {
        Some(known) => merged(&known, &now),
        None => now,
    });
    if sessions.len() > SESSIONS {
        let oldest = sessions.remove(0);
        sessions[0] = merged(&oldest, &sessions[0]);
    }
    let total = |name| Value::Number(sessions.iter().map(|each| counted(each, name)).sum());
    let mut fields: Vec<(&str, Value)> = FIGURES.map(|name| (name, total(name))).to_vec();
    fields.push(("sessions", Value::Array(sessions)));
    card.set("spent", object(fields));
}

fn ran(item: &Value) -> bool {
    let status = text(item, "status");
    text(item, "kind") == "tool"
        && text(item, "name") == "Bash"
        && !matches!(status, "" | "running")
}

fn polled(card: &mut Card) -> bool {
    let found = card.items_with(|items| {
        let at = items.iter().rposition(|item| reads(item).is_some())?;
        let (command, output, ok) = read(&items[..=at])?;
        let ok = ok || exits::calm(&items[at]);
        let outcome = tested::outcome(&command, &output, ok)?;
        set(&mut items[at], "tests", outcome.clone());
        Some(outcome)
    });
    let Some(outcome) = found else {
        return false;
    };
    card.set("tests", outcome);
    true
}

fn tested(card: &mut Card, event: &Value) -> bool {
    match text(event, "name") {
        "Bash" => {}
        "TaskOutput" => {
            card.items_with(|items| exits::polled(items));
            return polled(card);
        }
        _ => return false,
    }
    let output = said(event.get("text"));
    let ok = holds(event.get("ok"));
    let found = card.items_with(|items| {
        let item = items.iter_mut().rev().find(|item| ran(item))?;
        let command = item.get("input").map_or("", |input| text(input, "command"));
        let ok = ok || exits::calm(item);
        let outcome = tested::outcome(command, &output, ok)?;
        set(item, "tests", outcome.clone());
        Some(outcome)
    });
    let Some(outcome) = found else {
        return false;
    };
    card.set("tests", outcome);
    true
}

pub fn kept(card: &mut Card, event: &Value) -> bool {
    match text(event, "type") {
        "result" => {
            spent(card, event, true);
            clock::billed(&mut card.0);
            true
        }
        "spent" => {
            spent(card, event, false);
            true
        }
        "tool_result" => tested(card, event),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
