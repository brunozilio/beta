use sdk::{Definition, Kind, Node};
use std::collections::BTreeMap;

pub(super) fn check(definition: &Definition) -> Result<(), String> {
    let plain: Vec<&Node> = definition
        .nodes
        .iter()
        .filter(|node| !matches!(node.kind, Kind::Branch { .. }))
        .collect();
    let mut sources: BTreeMap<&str, Vec<&str>> = plain
        .iter()
        .map(|node| (node.id.as_str(), Vec::new()))
        .collect();
    for node in &plain {
        for to in edges(node) {
            if let Some(from) = sources.get_mut(to) {
                from.push(node.id.as_str());
            }
        }
    }
    let mut waiting: BTreeMap<&str, usize> =
        sources.iter().map(|(id, from)| (*id, from.len())).collect();
    let mut ready: Vec<&str> = waiting
        .iter()
        .filter(|(_, count)| **count == 0)
        .map(|(id, _)| *id)
        .collect();
    while let Some(id) = ready.pop() {
        waiting.remove(id);
        let Some(node) = definition.node(id) else {
            continue;
        };
        for to in edges(node) {
            if let Some(count) = waiting.get_mut(to) {
                *count = count.saturating_sub(1);
                if *count == 0 {
                    ready.push(to);
                }
            }
        }
    }
    let Some(mut on) = waiting.keys().next().copied() else {
        return Ok(());
    };
    for _ in 0..waiting.len() {
        let back = sources
            .get(on)
            .into_iter()
            .flatten()
            .find(|from| waiting.contains_key(*from));
        if let Some(back) = back {
            on = back;
        }
    }
    Err(format!(
        "node \"{on}\" is on a cycle that passes through no branch node, so the run would loop forever; end the loop with a branch whose otherwise leaves it"
    ))
}

fn edges(node: &Node) -> Vec<&str> {
    let mut found: Vec<&str> = node.next.iter().map(String::as_str).collect();
    match &node.kind {
        Kind::Step {
            on_error: Some(to), ..
        } => found.push(to),
        Kind::Parallel { branches, .. } => found.extend(branches.iter().map(String::as_str)),
        _ => {}
    }
    found
}
