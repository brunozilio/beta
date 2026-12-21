use crate::card::{Card, item};
use crate::deployments::{Deployment, Look, look, repository};
use crate::flow::Flow;
use crate::machine::now;
use crate::value::{figure, list, object, set, string, text, whole};
use json::Value;

pub const SETTLE: u64 = 30 * 60_000;
pub const BOUND: u64 = 6 * 60 * 60_000;
const TARGETS: usize = 10;

fn commit(sha: &str) -> bool {
    (40..=64).contains(&sha.len()) && sha.chars().all(|each| each.is_ascii_hexdigit())
}

pub fn target(pull: &Value, tree: &Value, at: u64) -> Option<Value> {
    let sha = text(pull, "commit");
    let (host, repo) = repository(text(pull, "url"))?;
    commit(sha).then(|| {
        object(vec![
            ("host", string(host)),
            ("repo", string(repo)),
            ("sha", string(sha)),
            ("number", pull.get("number").cloned().unwrap_or(Value::Null)),
            ("name", string(text(tree, "name"))),
            ("since", figure(at)),
            ("seen", Value::Array(Vec::new())),
        ])
    })
}

fn same(one: &Value, other: &Value) -> bool {
    text(one, "repo") == text(other, "repo") && text(one, "sha") == text(other, "sha")
}

pub fn watching(card: &Card) -> bool {
    !list(&card.0, "deploying").is_empty()
}

pub fn start(card: &mut Card, targets: Vec<Value>) {
    if targets.is_empty() {
        return;
    }
    let mut all = list(&card.0, "deploying").to_vec();
    for each in targets {
        if !all.iter().any(|kept| same(kept, &each)) {
            all.push(each);
        }
    }
    all.truncate(TARGETS);
    card.set("deploying", Value::Array(all));
}

fn kept(deployment: &Deployment) -> Value {
    object(vec![
        ("environment", string(&deployment.environment)),
        ("deployment", Value::Number(deployment.id as f64)),
        ("state", string(deployment.state)),
        ("link", string(&deployment.link)),
    ])
}

fn event(target: &Value, deployment: &Deployment) -> Option<Value> {
    let kind = match deployment.state {
        "deployed" => "deployed",
        "failed" => "deployFailed",
        _ => return None,
    };
    Some(item(
        "pull",
        vec![
            ("event", string(kind)),
            ("environment", string(&deployment.environment)),
            ("url", string(&deployment.link)),
            (
                "number",
                target.get("number").cloned().unwrap_or(Value::Null),
            ),
            ("repo", string(text(target, "name"))),
            ("sha", string(text(target, "sha"))),
        ],
    ))
}

pub fn advance(target: &Value, looked: Look, at: u64) -> (Option<Value>, Vec<Value>) {
    let found = match looked {
        Look::Never => return (None, Vec::new()),
        Look::Unread => None,
        Look::Found(found) => Some(found),
    };
    let mut next = target.clone();
    let mut items = Vec::new();
    if let Some(found) = found {
        items = found
            .iter()
            .filter_map(|each| event(target, each))
            .collect();
        set(
            &mut next,
            "seen",
            Value::Array(found.iter().map(kept).collect()),
        );
    }
    let seen = list(&next, "seen");
    let since = whole(target, "since").unwrap_or(0).max(0) as u64;
    let elapsed = at.saturating_sub(since);
    let settled = !seen.is_empty() && seen.iter().all(|each| text(each, "state") != "pending");
    let over = elapsed >= BOUND || (settled && elapsed >= SETTLE);
    ((!over).then_some(next), items)
}

pub fn told(card: &Card, each: &Value) -> bool {
    let alike = |kept: &&Value| {
        ["kind", "event", "environment", "sha"]
            .iter()
            .all(|name| text(kept, name) == text(each, name))
    };
    list(&card.0, "items").iter().any(|kept| alike(&kept))
}

pub fn record(
    card: &mut Card,
    updates: &[(Value, Option<Value>)],
    items: Vec<Value>,
) -> Vec<Value> {
    let mut fresh: Vec<Value> = Vec::new();
    for each in items {
        if !told(card, &each) {
            card.push(each.clone());
            fresh.push(each);
        }
    }
    let replaced = |kept: &Value| match updates.iter().find(|(old, _)| same(old, kept)) {
        Some((_, next)) => next.clone(),
        None => Some(kept.clone()),
    };
    let left: Vec<Value> = list(&card.0, "deploying")
        .iter()
        .filter_map(replaced)
        .collect();
    card.set(
        "deploying",
        match left.is_empty() {
            true => Value::Null,
            false => Value::Array(left),
        },
    );
    fresh
}

pub fn watch(flow: &Flow, card: &Card) {
    let Ok(programs) = flow.programs_for(card) else {
        return;
    };
    let at = now();
    let mut updates = Vec::new();
    let mut items = Vec::new();
    for target in list(&card.0, "deploying") {
        let (next, found) = advance(target, look(&programs, target), at);
        if next.as_ref() != Some(target) {
            updates.push((target.clone(), next));
        }
        items.extend(found.into_iter().filter(|each| !told(card, each)));
    }
    if updates.is_empty() && items.is_empty() {
        return;
    }
    let id = card.id();
    let fresh = flow.store.change(id, |card| record(card, &updates, items));
    for each in fresh.unwrap_or_default() {
        let outcome = match text(&each, "event") {
            "deployed" => "succeeded",
            _ => "failed",
        };
        let fields = [
            ("environment", text(&each, "environment")),
            ("outcome", outcome),
            ("sha", text(&each, "sha")),
        ];
        flow.did(id, "deployment", &fields);
    }
}

#[cfg(test)]
mod tests;
