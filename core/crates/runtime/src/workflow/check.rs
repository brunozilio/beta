mod cycles;
mod graph;
mod nodes;

use sdk::workflow::{Definition, Kind};

pub const MAX_NODES: usize = 1_000;
pub const MAX_NAME: usize = 128;
pub const MAX_BRANCHES: usize = 64;
pub const MAX_CASES: usize = 64;
pub const MAX_TERMS: usize = 256;
pub const MAX_ATTEMPTS: u32 = 1_000;
pub const MAX_TRANSITIONS: u64 = 1_000_000;

pub fn check(definition: &Definition) -> Result<(), String> {
    header(definition)?;
    nodes::check(definition)?;
    graph::check(definition)?;
    cycles::check(definition)
}

pub fn check_all(definitions: &[Definition]) -> Result<(), String> {
    for (index, definition) in definitions.iter().enumerate() {
        let (name, version) = (&definition.name, definition.version);
        check(definition).map_err(|error| format!("{name} version {version}: {error}"))?;
        let mut earlier = definitions.iter().take(index);
        if earlier.any(|other| other.name == *name && other.version == version) {
            return Err(format!(
                "{name} version {version} is given twice; keep one, or raise the version of the newer"
            ));
        }
    }
    for definition in definitions {
        for node in &definition.nodes {
            let Kind::Sub {
                workflow, version, ..
            } = &node.kind
            else {
                continue;
            };
            let known = |other: &Definition| other.name == *workflow && other.version == *version;
            if !definitions.iter().any(known) {
                return Err(format!(
                    "{} version {}: node \"{}\" runs {workflow} version {version}, which is not among the definitions; register it too",
                    definition.name, definition.version, node.id
                ));
            }
        }
    }
    Ok(())
}

fn header(definition: &Definition) -> Result<(), String> {
    named(&definition.name, "the workflow's name")?;
    if definition.version == 0 {
        return Err("the version must be at least 1".to_string());
    }
    if !(1..=MAX_TRANSITIONS).contains(&definition.max_transitions) {
        return Err(format!(
            "max_transitions must be from 1 to {MAX_TRANSITIONS}; {} is not",
            definition.max_transitions
        ));
    }
    if definition.nodes.is_empty() || definition.nodes.len() > MAX_NODES {
        return Err(format!(
            "a workflow holds from 1 to {MAX_NODES} nodes; this one holds {}; split it into child workflows",
            definition.nodes.len()
        ));
    }
    if definition.node(&definition.start).is_none() {
        return Err(format!(
            "the start \"{}\" is not a node; name one of the nodes as the start",
            definition.start
        ));
    }
    Ok(())
}

pub(crate) fn named(text: &str, what: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err(format!("{what} is empty; give it a name"));
    }
    if text.chars().count() > MAX_NAME {
        return Err(format!(
            "{what} \"{text}\" is longer than {MAX_NAME} characters; shorten it"
        ));
    }
    if text.chars().any(char::is_control) {
        return Err(format!(
            "{what} holds a control character; use printable characters only"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
