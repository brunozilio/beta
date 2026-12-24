use crate::value::{cut, figure, holds, list, object, set, string, text};
use json::Value;

const WORDS: usize = 4_000;
const LEAST: usize = 200;
const BRIEF: [&str; 14] = [
    "id",
    "key",
    "title",
    "column",
    "state",
    "project",
    "priority",
    "taskType",
    "planState",
    "added",
    "removed",
    "pull",
    "createdAt",
    "updatedAt",
];
const WHOLE: [&str; 11] = [
    "description",
    "link",
    "branch",
    "model",
    "effort",
    "buildMode",
    "brief",
    "plan",
    "queued",
    "opinion",
    "gate",
];
const HEAVY: [&str; 4] = ["images", "data", "input", "outline"];

fn kept(card: &Value, names: &[&str]) -> Vec<(String, Value)> {
    let found = names.iter().filter_map(|name| {
        let value = card.get(name).filter(|value| holds(Some(value)))?;
        Some((name.to_string(), short(value, WORDS)))
    });
    found.collect()
}

fn short(value: &Value, most: usize) -> Value {
    match value {
        Value::String(words) if words.chars().count() > most => {
            string(format!("{}… (cut)", cut(words, most)))
        }
        Value::Array(all) => Value::Array(all.iter().map(|each| short(each, most)).collect()),
        Value::Object(fields) => {
            let each = |(name, value): &(String, Value)| (name.clone(), short(value, most));
            Value::Object(fields.iter().map(each).collect())
        }
        other => other.clone(),
    }
}

pub fn is_task(told: &Value) -> bool {
    !text(told, "id").is_empty() && told.get("column").is_some() && told.get("items").is_some()
}

fn waits(item: &&Value) -> bool {
    text(item, "status") == "pending" && ["ask", "dialog"].contains(&text(item, "kind"))
}

pub fn brief(card: &Value) -> Value {
    let mut made = Value::Object(kept(card, &BRIEF));
    let queue = card.get("lane").and_then(|lane| lane.get("place"));
    if let Some(place) = queue {
        set(&mut made, "queue", place.clone());
    }
    let waiting = list(card, "items").iter().rev().filter(waits);
    let waiting: Vec<Value> = waiting.map(|item| short(item, WORDS)).collect();
    if !waiting.is_empty() {
        set(&mut made, "waitingFor", Value::Array(waiting));
    }
    made
}

fn told(item: &Value) -> Value {
    let most = match text(item, "kind") {
        "tool" | "thought" => LEAST,
        _ => WORDS,
    };
    let fields = item.as_object().unwrap_or_default().iter();
    let light = fields.filter(|(name, _)| !HEAVY.contains(&name.as_str()));
    let each = |(name, value): &(String, Value)| (name.clone(), short(value, most));
    Value::Object(light.map(each).collect())
}

fn thread(each: &Value) -> Value {
    if !holds(each.get("resolved")) {
        return short(each, WORDS);
    }
    let named = ["id", "path", "line"].into_iter();
    let mut made: Vec<(&str, Value)> = named
        .filter_map(|name| Some((name, each.get(name)?.clone())))
        .collect();
    made.push(("resolved", Value::Bool(true)));
    object(made)
}

pub fn whole(card: &Value, (before, count): (Option<usize>, usize)) -> Value {
    let mut made = brief(card);
    for (name, value) in kept(card, &WHOLE) {
        set(&mut made, &name, value);
    }
    let threads = list(card, "threads");
    if !threads.is_empty() {
        let told = threads.iter().map(thread).collect();
        set(&mut made, "threads", Value::Array(told));
    }
    let items = list(card, "items");
    let end = before.unwrap_or(items.len()).min(items.len());
    let start = end.saturating_sub(count);
    let shown = items[start..end].iter().map(told).collect();
    set(&mut made, "conversation", Value::Array(shown));
    if start > 0 {
        set(&mut made, "before", figure(start as u64));
    }
    made
}

pub fn page(all: Vec<Value>, (from, count): (usize, usize)) -> Value {
    let total = all.len();
    let shown: Vec<Value> = all.into_iter().skip(from).take(count).collect();
    let next = from + shown.len();
    let mut made = object(vec![
        ("total", figure(total as u64)),
        ("tasks", Value::Array(shown)),
    ]);
    if next < total {
        set(&mut made, "next", figure(next as u64));
    }
    made
}
