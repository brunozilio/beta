mod codec;
mod compare;

use compare::{contains, order, same};
use json::Value;
use std::cmp::Ordering;

pub const ROOTS: [&str; 3] = ["input", "steps", "signals"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    In,
    Contains,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Condition {
    Compare { path: String, op: Op, value: Value },
    Exists { path: String },
    All(Vec<Condition>),
    Any(Vec<Condition>),
    Not(Box<Condition>),
}

impl Condition {
    pub fn holds(&self, state: &Value) -> bool {
        match self {
            Condition::Compare { path, op, value } => {
                let found = lookup(state, path).unwrap_or(&Value::Null);
                compares(*op, found, value)
            }
            Condition::Exists { path } => lookup(state, path).is_some(),
            Condition::All(each) => each.iter().all(|condition| condition.holds(state)),
            Condition::Any(each) => each.iter().any(|condition| condition.holds(state)),
            Condition::Not(inner) => !inner.holds(state),
        }
    }
}

fn compares(op: Op, found: &Value, literal: &Value) -> bool {
    let ordered = |wanted: &[Ordering]| order(found, literal).is_some_and(|o| wanted.contains(&o));
    match op {
        Op::Eq => same(found, literal),
        Op::Ne => !same(found, literal),
        Op::Lt => ordered(&[Ordering::Less]),
        Op::Le => ordered(&[Ordering::Less, Ordering::Equal]),
        Op::Gt => ordered(&[Ordering::Greater]),
        Op::Ge => ordered(&[Ordering::Greater, Ordering::Equal]),
        Op::In => contains(literal, found),
        Op::Contains => contains(found, literal),
    }
}

pub fn lookup<'a>(state: &'a Value, path: &str) -> Option<&'a Value> {
    let parts: Vec<&str> = path.split('.').collect();
    match parts.as_slice() {
        [root @ ("steps" | "signals"), rest @ ..] if !rest.is_empty() => {
            let named = state.get(root)?;
            (1..=rest.len()).find_map(|taken| {
                let found = named.get(&rest[..taken].join("."))?;
                descend(found, &rest[taken..])
            })
        }
        _ => descend(state, &parts),
    }
}

fn descend<'a>(from: &'a Value, parts: &[&str]) -> Option<&'a Value> {
    parts.iter().try_fold(from, |at, part| match at {
        Value::Object(_) => at.get(part),
        Value::Array(items) => part.parse::<usize>().ok().and_then(|i| items.get(i)),
        _ => None,
    })
}

pub fn check_path(path: &str) -> Result<(), String> {
    let mut parts = path.split('.');
    let root = parts.next().unwrap_or_default();
    if !ROOTS.contains(&root) {
        return Err(format!(
            "the path \"{path}\" must start with input, steps or signals, such as input.amount"
        ));
    }
    if path.split('.').any(|part| part.trim().is_empty()) {
        return Err(format!(
            "the path \"{path}\" has an empty part; separate names with single dots"
        ));
    }
    Ok(())
}

pub fn state(input: Value, steps: Vec<(String, Value)>, signals: Vec<(String, Value)>) -> Value {
    Value::Object(vec![
        ("input".to_string(), input),
        ("steps".to_string(), Value::Object(steps)),
        ("signals".to_string(), Value::Object(signals)),
    ])
}

#[cfg(test)]
mod tests;
