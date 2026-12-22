use super::begun;
use crate::agents::again;
use crate::value::{holds, said, string, text};
use json::Value;

pub fn started(items: &mut Vec<Value>, event: &Value) -> bool {
    if holds(event.get("carried")) && again(items, text(event, "id")) {
        return true;
    }
    let agent = said(event.get("agent"));
    let label = match said(event.get("label")) {
        label if label.is_empty() => agent.clone(),
        label => label,
    };
    let fields = vec![
        ("agent", string(agent)),
        ("label", string(label)),
        ("own", Value::Bool(event.get("prompt").is_some())),
    ];
    items.push(begun("agent", event, fields));
    true
}
