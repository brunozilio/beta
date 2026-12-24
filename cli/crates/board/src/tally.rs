use crate::background::{read, reads};
use crate::card::Card;
use crate::clock;
use crate::exits;
use crate::tested;
use crate::value::{holds, list, object, said, set, string, text, whole};
use crate::verdicts;
use json::Value;

const SESSIONS: usize = 40;
const PROMPT: [&str; 3] = ["input", "cache_read", "cache_write"];
const FULL: &str = "full";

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

fn priced(value: &Value) -> bool {
    let cost = value.get("cost").and_then(Value::as_f64).is_some();
    cost && value.get("priced") != Some(&Value::Bool(false))
}

fn known(cost: f64, known: bool) -> Value {
    match known {
        true => Value::Number(cost),
        false => Value::Null,
    }
}

fn session(id: &str, usage: &Value) -> Value {
    let input = PROMPT.map(|name| counted(usage, name)).iter().sum();
    object(vec![
        ("id", string(id)),
        ("input", Value::Number(input)),
        ("output", Value::Number(counted(usage, "output"))),
        ("cost", known(counted(usage, "cost"), priced(usage))),
        (FULL, Value::Bool(true)),
    ])
}

fn added(each: &[&Value]) -> Vec<(&'static str, Value)> {
    let sum = |name: &str| each.iter().map(|each| counted(each, name)).sum();
    let all = each.iter().all(|each| priced(each));
    vec![
        ("input", Value::Number(sum("input"))),
        ("output", Value::Number(sum("output"))),
        ("cost", known(sum("cost"), all)),
    ]
}

fn merged(older: &Value, newer: &Value) -> Value {
    let mut fields = vec![("id", string(text(newer, "id")))];
    fields.extend(added(&[older, newer]));
    fields.push((FULL, Value::Bool(full(older) && full(newer))));
    object(fields)
}

pub fn full(session: &Value) -> bool {
    session.get(FULL) == Some(&Value::Bool(true))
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
    let mut fields = added(&sessions.iter().collect::<Vec<_>>());
    fields.push(("sessions", Value::Array(sessions)));
    card.set("spent", object(fields));
}

fn ran(item: &Value) -> bool {
    let status = text(item, "status");
    text(item, "kind") == "tool"
        && text(item, "name") == "Bash"
        && !matches!(status, "" | "running")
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
    verdicts::told(card, found, text(event, "name") != "Bash");
    true
}

fn ended(job: &Value) -> Option<Value> {
    let exit = whole(job, "exit").filter(|exit| *exit >= 0)?;
    let ended = (text(job, "tail"), exit == 0);
    let mut found = tested::outcome(text(job, "command"), ended, false)?;
    set(&mut found, "job", string(text(job, "id")));
    Some(found)
}

pub fn apart(card: &mut Card, job: &Value) {
    if let Some(found) = ended(job) {
        verdicts::told(card, found, false);
    }
}

pub fn stale(card: &Card) -> bool {
    let none = |name: &str| card.0.get(name).is_none_or(|each| *each == Value::Null);
    !none("tests") && none(verdicts::FIELD)
}

fn retold(items: &mut [Value], at: usize) -> Option<Value> {
    let item = &items[at];
    let ended = (text(item, "output"), text(item, "status") == "done");
    let found = match ran(item) {
        true => run_of(item, ended),
        false => read_of(&items[..=at]),
    };
    if found.is_some() || item.get("tests").is_some() {
        let told = found.clone().unwrap_or(Value::Null);
        set(&mut items[at], "tests", told);
    }
    found
}

pub fn reread(card: &mut Card) {
    let when = |each: &Value, name: &str| whole(each, name).unwrap_or(0);
    let mut all = card.items_with(|items| {
        let count = items.len();
        let each = |at: usize| {
            let read = !ran(&items[at]);
            retold(items, at).map(|found| (when(&items[at], "at"), found, read))
        };
        (0..count).filter_map(each).collect::<Vec<_>>()
    });
    for job in list(&card.0, "jobs") {
        all.extend(ended(job).map(|found| (when(job, "ended"), found, false)));
    }
    all.sort_by_key(|(at, ..)| *at);
    card.set("tests", Value::Null);
    card.set(verdicts::FIELD, Value::Null);
    for (_, found, read) in all {
        verdicts::told(card, found, read);
    }
}

pub fn settled(card: &mut Card, session: &str, usage: Value) {
    let fields = vec![("session", string(session)), ("usage", usage)];
    spent(card, &object(fields), true);
    if card.is("session", session) {
        clock::billed(&mut card.0);
    }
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

pub fn cost(result: Option<&Value>) -> f64 {
    let usage = result.and_then(|result| result.get("usage"));
    let cost = usage.and_then(|usage| usage.get("cost"));
    let cost = cost.and_then(Value::as_f64);
    cost.filter(|cost| cost.is_finite() && *cost > 0.0)
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests;
