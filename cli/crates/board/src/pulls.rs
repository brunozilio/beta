use crate::card::item;
use crate::people::Person;
use crate::value::{list, object, set, string, text};
use json::Value;

fn field(pull: &Value, name: &str) -> Value {
    pull.get(name).cloned().unwrap_or(Value::Null)
}

fn event(kind: &str, pull: &Value, tree: &Value, more: Vec<(&str, Value)>) -> Value {
    let mut fields = vec![
        ("event", string(kind)),
        ("number", field(pull, "number")),
        ("url", field(pull, "url")),
        ("repo", string(text(tree, "name"))),
    ];
    fields.extend(more);
    item("pull", fields)
}

pub fn opened(pull: &Value, tree: &Value) -> Value {
    let counts = vec![
        ("added", field(pull, "additions")),
        ("removed", field(pull, "deletions")),
    ];
    event("opened", pull, tree, counts)
}

pub fn opened_by(items: &mut [Value], had: usize, by: &Person) {
    let who = object(vec![("id", string(&by.id)), ("name", string(&by.name))]);
    let opened = |each: &&mut Value| text(each, "event") == "opened";
    for each in items.iter_mut().skip(had).filter(opened) {
        set(each, "by", who.clone());
    }
}

fn reviewed(review: &Value) -> Option<&'static str> {
    match text(review, "state") {
        "APPROVED" => Some("approved"),
        "CHANGES_REQUESTED" | "COMMENTED" => Some("reviewed"),
        _ => None,
    }
}

pub fn learned(known: &Value, seen: &Value, tree: &Value) -> Vec<Value> {
    let before = list(known, "reviews");
    let new = |review: &&Value| !before.contains(review);
    let mut found: Vec<Value> = list(seen, "reviews")
        .iter()
        .filter(new)
        .filter_map(|review| {
            let kind = reviewed(review)?;
            let by = object(vec![("name", string(text(review, "by")))]);
            let fields = vec![("by", by), ("state", string(text(review, "state")))];
            Some(event(kind, seen, tree, fields))
        })
        .collect();
    let merged = |pull: &Value| text(pull, "state") == "MERGED";
    if merged(seen) && !merged(known) {
        found.push(event("merged", seen, tree, Vec::new()));
    }
    found
}

#[cfg(test)]
mod tests;
