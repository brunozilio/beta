use crate::card::{Card, item};
use crate::machine::now;
use crate::tasks::trees_of;
use crate::value::{figure, list, object, said, set, string, text, whole};
use json::Value;

pub const CONFLICT: &str = "conflict";
pub const CHECKS: &str = "checks";
const FAILED: &str = "checksFailed";

pub fn open(pull: &Value) -> bool {
    text(pull, "state") == "OPEN"
}

pub fn conflicting(pull: &Value) -> bool {
    open(pull) && text(pull, "mergeable") == "CONFLICTING"
}

pub fn failing(pull: &Value) -> bool {
    open(pull) && text(pull, "checks") == "failing"
}

pub fn failed_checks(pull: &Value) -> Vec<Value> {
    let failed = |each: &&Value| text(each, "state") == "failed";
    let named = |each: &Value| {
        object(vec![
            ("name", string(text(each, "name"))),
            ("link", string(text(each, "link"))),
        ])
    };
    let all = list(pull, "checkList").iter();
    all.filter(failed).map(named).collect()
}

pub fn target(tree: &Value) -> &str {
    let base = text(tree, "base");
    base.strip_prefix("origin/").unwrap_or(base)
}

fn about(each: &Value, event: &str, (number, repo): (&str, &str)) -> bool {
    text(each, "kind") == "pull"
        && text(each, "event") == event
        && text(each, "repo") == repo
        && said(each.get("number")) == number
        && each.get("settled").is_none()
}

pub fn since(card: &Card, what: &str) -> Vec<(String, usize)> {
    let (event, bad): (&str, fn(&Value) -> bool) = match what {
        CONFLICT => (CONFLICT, conflicting),
        _ => (FAILED, failing),
    };
    let trees = trees_of(card);
    let began = |tree: &Value| {
        let pull = tree.get("pull").filter(|pull| bad(pull))?;
        let number = said(pull.get("number"));
        let named = (number.as_str(), text(tree, "name"));
        let mut items = card.items().iter();
        let at = items.rposition(|each| about(each, event, named));
        Some((format!("{} #{number}", named.1), at.unwrap_or(0)))
    };
    trees.iter().filter_map(began).collect()
}

fn told(items: &mut Vec<Value>, event: &str, tree: &Value, (now_bad, over): (bool, bool)) -> bool {
    let pull = tree.get("pull").unwrap_or(&Value::Null);
    let number = said(pull.get("number"));
    let named = (number.as_str(), text(tree, "name"));
    let known = items.iter().rposition(|each| about(each, event, named));
    let checks = Value::Array(failed_checks(pull));
    match known.and_then(|at| items.get_mut(at)) {
        Some(found) if over => set(found, "settled", figure(now())),
        Some(found) if now_bad && event == FAILED && found.get("checks") != Some(&checks) => {
            set(found, "checks", checks);
        }
        None if now_bad => {
            let mut fields = vec![
                ("event", string(event)),
                ("number", pull.get("number").cloned().unwrap_or(Value::Null)),
                ("url", string(text(pull, "url"))),
                ("repo", string(text(tree, "name"))),
            ];
            fields.push(match event {
                FAILED => ("checks", checks),
                _ => ("base", string(target(tree))),
            });
            items.push(item("pull", fields));
        }
        _ => return false,
    }
    true
}

pub fn noticed(card: &mut Card) -> bool {
    let trees = trees_of(card);
    card.items_with(|items| {
        let mut changed = false;
        for tree in &trees {
            let Some(pull) = tree.get("pull").filter(|pull| **pull != Value::Null) else {
                continue;
            };
            let clean = !open(pull) || text(pull, "mergeable") == "MERGEABLE";
            let ran = whole(pull, "checksRan").unwrap_or(0) > 0;
            let passed = !open(pull) || (text(pull, "checks") == "passing" && ran);
            changed |= told(items, CONFLICT, tree, (conflicting(pull), clean));
            changed |= told(items, FAILED, tree, (failing(pull), passed));
        }
        changed
    })
}

#[cfg(test)]
mod tests;
