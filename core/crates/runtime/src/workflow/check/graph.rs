use sdk::workflow::{Definition, Kind, Node};
use std::collections::{BTreeMap, BTreeSet};

type Region = Option<(String, usize)>;

pub(super) fn check(definition: &Definition) -> Result<(), String> {
    let undos = undos(definition)?;
    let owners = regions(definition, &undos)?;
    let lost = definition
        .nodes
        .iter()
        .find(|node| !owners.contains_key(node.id.as_str()) && !undos.contains(node.id.as_str()));
    match lost {
        Some(node) => Err(format!(
            "node \"{}\" cannot be reached from the start \"{}\"; link it from another node or remove it",
            node.id, definition.start
        )),
        None => Ok(()),
    }
}

fn undos(definition: &Definition) -> Result<BTreeSet<&str>, String> {
    let named = definition.nodes.iter().filter_map(|node| match &node.kind {
        Kind::Step {
            undo: Some(undo), ..
        } => Some(undo.as_str()),
        _ => None,
    });
    let undos: BTreeSet<&str> = named.collect();
    for undo in &undos {
        let Some(node) = definition.node(undo) else {
            continue;
        };
        let routes = matches!(
            &node.kind,
            Kind::Step { undo: Some(_), .. }
                | Kind::Step {
                    on_error: Some(_),
                    ..
                }
        );
        if node.next.is_some() || routes {
            return Err(format!(
                "node \"{undo}\" is an undo, which runs alone during compensation; remove its next, on_error and undo"
            ));
        }
    }
    Ok(undos)
}

fn regions<'a>(
    definition: &'a Definition,
    undos: &BTreeSet<&str>,
) -> Result<BTreeMap<&'a str, Region>, String> {
    let mut owners: BTreeMap<&str, Region> = BTreeMap::new();
    let mut stack: Vec<(&str, Region)> = vec![(definition.start.as_str(), None)];
    while let Some((id, region)) = stack.pop() {
        if undos.contains(id) {
            return Err(format!(
                "the flow reaches \"{id}\", which is the undo of a step; an undo runs only during compensation, so route the flow to another node"
            ));
        }
        match owners.get(id) {
            Some(owner) if *owner == region => continue,
            Some(owner) => return Err(conflict(id, owner, &region)),
            None => {}
        }
        owners.insert(id, region.clone());
        if let Some(node) = definition.node(id) {
            stack.extend(successors(node, &region));
        }
    }
    Ok(owners)
}

fn successors<'a>(node: &'a Node, region: &Region) -> Vec<(&'a str, Region)> {
    let mut found: Vec<(&str, Region)> = Vec::new();
    let mut same = |to: &'a String| found.push((to.as_str(), region.clone()));
    if let Some(next) = &node.next {
        same(next);
    }
    if let Some(to) = node.kind.on_error() {
        same(to);
    }
    match &node.kind {
        Kind::Branch { cases, otherwise } => {
            cases.iter().for_each(|case| same(&case.to));
            otherwise.iter().for_each(&mut same);
        }
        Kind::Parallel { branches, .. } => {
            let inner = branches.iter().enumerate();
            found
                .extend(inner.map(|(index, head)| (head.as_str(), Some((node.id.clone(), index)))));
        }
        _ => {}
    }
    found
}

fn conflict(id: &str, owner: &Region, other: &Region) -> String {
    format!(
        "node \"{id}\" is reached from {} and from {}; each parallel branch must keep to nodes of its own and end at a node with no next, and the flow goes on after the join from the parallel's next, so give each branch its own nodes",
        describe(owner),
        describe(other)
    )
}

fn describe(region: &Region) -> String {
    match region {
        None => "the main path".to_string(),
        Some((parallel, index)) => format!(
            "branch {} of parallel \"{parallel}\"",
            index.saturating_add(1)
        ),
    }
}
