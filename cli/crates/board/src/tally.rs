use crate::background::{read, reads};
use crate::card::Card;
use crate::clock;
use crate::exits;
use crate::tested;
use crate::value::{holds, list, object, said, set, string, text, whole};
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

fn spent(card: &mut Card, event: &Value, all: bool) {
    let usage = event.get("usage").cloned().unwrap_or(Value::Null);
    let id = said(event.get("session"));
    let before = card.0.get("spent").cloned().unwrap_or(Value::Null);
    let mut sessions: Vec<Value> = list(&before, "sessions").to_vec();
    let known = sessions.iter().position(|each| text(each, "id") == id);
    let known = known.map(|at| sessions.remove(at));
    let now = session(&id, &usage);
    sessions.push(match known.filter(|_| !all) {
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

fn best(card: &mut Card, found: Value) {
    let before = card.0.get("tests").filter(|tests| **tests != Value::Null);
    if before.is_none_or(|before| tested::replaces(&found, before)) {
        card.set("tests", found);
    }
}

fn read_of(items: &[Value]) -> Option<Value> {
    let last = items.last()?;
    let job = reads(last)?.to_string();
    let (command, output, ok) = read(items)?;
    let ok = ok || exits::calm(last);
    let mut found = tested::outcome(&command, (&output, ok), true)?;
    set(&mut found, "job", string(job));
    Some(found)
}

fn run_of(item: &Value, (output, ok): (&str, bool)) -> Option<Value> {
    let command = item.get("input").map_or("", |input| text(input, "command"));
    tested::outcome(command, (output, ok || exits::calm(item)), true)
}

fn tested(card: &mut Card, event: &Value) -> bool {
    let output = said(event.get("text"));
    let ok = holds(event.get("ok"));
    let found = card.items_with(|items| {
        let (at, found) = match text(event, "name") {
            "Bash" => {
                let at = items.iter().rposition(ran)?;
                (at, run_of(&items[at], (&output, ok))?)
            }
            "TaskOutput" => {
                exits::polled(items);
                let at = items.iter().rposition(|item| reads(item).is_some())?;
                (at, read_of(&items[..=at])?)
            }
            _ => return None,
        };
        set(&mut items[at], "tests", found.clone());
        Some(found)
    });
    let Some(found) = found else {
        return false;
    };
    best(card, found);
    true
}

pub fn apart(card: &mut Card, job: &Value) {
    let Some(exit) = whole(job, "exit").filter(|exit| *exit >= 0) else {
        return;
    };
    let ended = (text(job, "tail"), exit == 0);
    if let Some(mut found) = tested::outcome(text(job, "command"), ended, false) {
        set(&mut found, "job", string(text(job, "id")));
        best(card, found);
    }
}

pub fn stale(card: &Card) -> bool {
    let tests = card.0.get("tests").filter(|tests| **tests != Value::Null);
    tests.is_some_and(|tests| tests.get("wide").is_none())
}

pub fn reread(card: &mut Card) {
    let all = card.items_with(|items| {
        let mut all = Vec::new();
        for at in 0..items.len() {
            let item = &items[at];
            let ended = (text(item, "output"), text(item, "status") == "done");
            let found = match ran(item) {
                true => run_of(item, ended),
                false => read_of(&items[..=at]),
            };
            if found.is_some() || item.get("tests").is_some() {
                set(
                    &mut items[at],
                    "tests",
                    found.clone().unwrap_or(Value::Null),
                );
            }
            all.extend(found);
        }
        all
    });
    card.set("tests", Value::Null);
    all.into_iter().for_each(|found| best(card, found));
    for job in list(&card.0, "jobs").to_vec() {
        apart(card, &job);
    }
}

pub fn settled(card: &mut Card, session: &str, usage: Value) {
    let fields = vec![("session", string(session)), ("usage", usage)];
    spent(card, &object(fields), true);
    clock::billed(&mut card.0);
}

pub fn kept(card: &mut Card, event: &Value) -> bool {
    match text(event, "type") {
        "result" => {
            spent(card, event, true);
            clock::billed(&mut card.0);
            true
        }
        "spent" => {
            spent(card, event, holds(event.get("whole")));
            true
        }
        "tool_result" => tested(card, event),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
