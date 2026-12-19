mod kind;

use super::{Definition, MAX_TRANSITIONS, Node};
use crate::workflow::fields::{Fields, object, string, unsigned};
use json::Value;

const DEFINITION: [&str; 5] = ["name", "version", "start", "nodes", "max_transitions"];

pub fn parse(text: &str) -> Result<Definition, String> {
    let value =
        json::parse(text).map_err(|error| format!("the definition is not JSON: {error}"))?;
    read(&value)
}

pub fn read(value: &Value) -> Result<Definition, String> {
    let fields = Fields::of(value, "definition", &DEFINITION)?;
    let version = fields.count("version")?;
    if version == 0 {
        return Err("definition.version must be at least 1".to_string());
    }
    let max_transitions = fields.whole_or("max_transitions")?;
    if max_transitions == Some(0) {
        return Err(
            "definition.max_transitions must be at least 1; remove it to keep the default of 1000"
                .to_string(),
        );
    }
    let listed = fields.list("nodes")?.iter().enumerate();
    let nodes = listed
        .map(|(index, node)| node_at(node, index))
        .collect::<Result<Vec<Node>, String>>()?;
    Ok(Definition {
        name: fields.name("name")?,
        version,
        start: fields.name("start")?,
        nodes,
        max_transitions: max_transitions.unwrap_or(MAX_TRANSITIONS),
    })
}

pub fn write(definition: &Definition) -> Value {
    let nodes = definition.nodes.iter().map(node_json).collect();
    object(vec![
        ("name", string(&definition.name)),
        ("version", unsigned(u64::from(definition.version))),
        ("start", string(&definition.start)),
        ("nodes", Value::Array(nodes)),
        ("max_transitions", unsigned(definition.max_transitions)),
    ])
}

fn node_at(value: &Value, index: usize) -> Result<Node, String> {
    let named = value.get("id").and_then(Value::as_str);
    let what = match named {
        Some(id) => format!("node \"{id}\""),
        None => format!("nodes[{index}]"),
    };
    kind::node(value, &what)
}

fn node_json(node: &Node) -> Value {
    let mut fields = vec![
        ("id".to_string(), string(&node.id)),
        ("kind".to_string(), string(node.kind.name())),
    ];
    if let Some(next) = &node.next {
        fields.push(("next".to_string(), string(next)));
    }
    fields.extend(kind::fields(&node.kind));
    Value::Object(fields)
}

#[cfg(test)]
mod tests;
