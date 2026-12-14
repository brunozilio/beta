use super::ID;
use builtin::ai_providers::jv::Jv;
use builtin::ai_providers::support::items;
use json::Value;
use sdk::{Capabilities, Model, Page};

const SKIPPED: [&str; 5] = ["imagine", "image", "embedding", "tts", "video"];

const WITH_EFFORT: [&str; 5] = [
    "grok-3-mini",
    "grok-4.20-multi-agent",
    "grok-4.3",
    "grok-4.5",
    "grok-4.6",
];
const EXTRA_HIGH: [&str; 1] = ["grok-4.6"];

pub fn dials(id: &str) -> bool {
    let lower = id.to_lowercase();
    WITH_EFFORT.iter().any(|prefix| lower.starts_with(prefix))
}

pub fn known(id: &str) -> Vec<String> {
    let lower = id.to_lowercase();
    let extra = EXTRA_HIGH
        .iter()
        .any(|family| lower == *family || lower.starts_with(&format!("{family}-")));
    let found: &[&str] = if extra {
        &["low", "medium", "high", "xhigh"]
    } else {
        &["low", "medium", "high"]
    };
    found.iter().map(|level| (*level).to_string()).collect()
}

fn window_of(item: &Value) -> Option<u64> {
    let largest = item
        .list("context_windows")
        .iter()
        .filter_map(Value::as_f64)
        .fold(None, |most: Option<f64>, each| {
            Some(most.map_or(each, |most| most.max(each)))
        });
    let found = largest
        .map(Value::Number)
        .or_else(|| {
            [item.at("context_window"), item.at("context_length")]
                .into_iter()
                .find(|value| !matches!(value, Value::Null))
                .cloned()
        })
        .unwrap_or(Value::Null);
    builtin::ai_providers::wires::catalog::positive(&found)
}

fn model_of(item: &Value) -> Option<Model> {
    let id = item.text("id");
    let lower = id.to_lowercase();
    if !lower.starts_with("grok") || SKIPPED.iter().any(|part| lower.contains(part)) {
        return None;
    }
    let mut found = Model::new(ID, id, &format!("{id} (Grok)"));
    found.window = window_of(item);
    let reasons = match item.at("supports_reasoning_effort") {
        Value::Bool(flag) => *flag,
        _ => dials(id),
    };
    found.capabilities = Some(Capabilities {
        reasoning: reasons,
        reasoning_levels: if dials(id) { known(id) } else { Vec::new() },
        ..Capabilities::default()
    });
    Some(found)
}

pub fn page(value: &Value) -> Result<Page, String> {
    let models = items(value, "data")?.iter().filter_map(model_of).collect();
    Ok(Page { models, next: None })
}

#[cfg(test)]
mod tests;
