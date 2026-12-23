use super::RECORD;
use super::fields::{object, string, text};
use super::transcript::{Commit, Seen};
use json::Value;

const HELPER: &str = "helper";
const DROPPED: &str = "dropped";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Helped {
    pub at: i64,
    pub agent: String,
    pub seen: Seen,
}

fn counts(pairs: &[(String, u64)]) -> Value {
    let pair = |(name, count): &(String, u64)| {
        Value::Array(vec![string(name), Value::Number(*count as f64)])
    };
    Value::Array(pairs.iter().map(pair).collect())
}

fn counts_from(value: Option<&Value>) -> Vec<(String, u64)> {
    let pairs = value.and_then(Value::as_array).unwrap_or_default();
    let pair = |pair: &Value| {
        let pair = pair.as_array()?;
        let name = pair.first()?.as_str()?.to_string();
        Some((name, pair.get(1)?.as_f64()?.max(0.0) as u64))
    };
    pairs.iter().filter_map(pair).collect()
}

fn numbers(seen: &Seen) -> [(&'static str, u64); 10] {
    [
        ("steps", seen.steps),
        ("calls", seen.calls),
        ("errors", seen.errors),
        ("declined", seen.declined),
        ("cancelled", seen.cancelled),
        ("unattended", seen.unattended),
        ("asked", seen.asked),
        ("memory_reads", seen.memory_reads),
        ("memory_writes", seen.memory_writes),
        ("visible", seen.visible),
    ]
}

pub fn helped_json(helped: &Helped) -> Value {
    let head = vec![
        (RECORD, string(HELPER)),
        ("at", Value::Number(helped.at as f64)),
        ("agent", string(&helped.agent)),
    ];
    seen_json(head, &helped.seen)
}

pub fn dropped_json(at: i64, seen: &Seen) -> Value {
    let head = vec![
        (RECORD, string(DROPPED)),
        ("at", Value::Number(at as f64)),
        ("turns", Value::Number(seen.turns as f64)),
        ("intervened", Value::Number(seen.intervened as f64)),
    ];
    seen_json(head, seen)
}

fn seen_json(mut fields: Vec<(&str, Value)>, seen: &Seen) -> Value {
    for (key, count) in numbers(seen) {
        fields.push((key, Value::Number(count as f64)));
    }
    fields.push(("tools", counts(&seen.tools)));
    fields.push(("skills", counts(&seen.skills)));
    fields.push(("blocked", counts(&seen.blocked)));
    let commit = |commit: &Commit| {
        object(vec![
            ("folder", string(&commit.folder)),
            ("sha", string(&commit.sha)),
        ])
    };
    let commits = seen.commits.iter().map(commit).collect();
    fields.push(("commits", Value::Array(commits)));
    let pulls = seen.pulls.iter().map(|url| string(url)).collect();
    fields.push(("pulls", Value::Array(pulls)));
    object(fields)
}

fn number(value: &Value, key: &str) -> f64 {
    value.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

pub fn helped_from(value: &Value) -> Option<Helped> {
    (text(value, RECORD) == HELPER).then(|| Helped {
        at: number(value, "at") as i64,
        agent: text(value, "agent").to_string(),
        seen: seen_from(value),
    })
}

pub fn dropped_from(value: &Value) -> Option<(i64, Seen)> {
    let read = || {
        let mut seen = seen_from(value);
        seen.turns = number(value, "turns").max(0.0) as u64;
        seen.intervened = number(value, "intervened").max(0.0) as u64;
        (number(value, "at") as i64, seen)
    };
    (text(value, RECORD) == DROPPED).then(read)
}

fn seen_from(value: &Value) -> Seen {
    let listed = |key: &str| value.get(key).and_then(Value::as_array).unwrap_or_default();
    let mut seen = Seen::default();
    let keys: Vec<&str> = numbers(&seen).iter().map(|(key, _)| *key).collect();
    let fields = [
        &mut seen.steps,
        &mut seen.calls,
        &mut seen.errors,
        &mut seen.declined,
        &mut seen.cancelled,
        &mut seen.unattended,
        &mut seen.asked,
        &mut seen.memory_reads,
        &mut seen.memory_writes,
        &mut seen.visible,
    ];
    for (field, key) in fields.into_iter().zip(keys) {
        *field = number(value, key).max(0.0) as u64;
    }
    seen.tools = counts_from(value.get("tools"));
    seen.skills = counts_from(value.get("skills"));
    seen.blocked = counts_from(value.get("blocked"));
    let commit = |commit: &Value| Commit {
        folder: text(commit, "folder").to_string(),
        sha: text(commit, "sha").to_string(),
    };
    seen.commits = listed("commits").iter().map(commit).collect();
    let pulls = listed("pulls").iter().filter_map(Value::as_str);
    seen.pulls = pulls.map(str::to_string).collect();
    seen
}

#[cfg(test)]
mod tests;
