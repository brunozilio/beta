use crate::ai_providers::jv::Jv;
use json::Value;
use sdk::{Capabilities, Model};

pub fn levels(item: &Value) -> Vec<String> {
    item.list("supported_reasoning_levels")
        .iter()
        .filter_map(|level| level.get("effort").and_then(Value::as_str))
        .map(str::to_string)
        .collect()
}

pub fn positive(value: &Value) -> Option<u64> {
    value
        .as_f64()
        .filter(|n| *n > 0.0 && n.fract() == 0.0 && *n <= 9_007_199_254_740_991.0)
        .map(|n| n as u64)
}

fn adaptive(item: &Value) -> bool {
    item.at("capabilities")
        .at("thinking")
        .at("types")
        .at("adaptive")
        .at("supported")
        == &Value::Bool(true)
}

pub struct Fields {
    pub id: &'static str,
    pub window: &'static str,
}

pub const DEFAULT_FIELDS: Fields = Fields {
    id: "id",
    window: "max_input_tokens",
};

pub fn model(provider: &str, item: &Value, fields: &Fields) -> Option<Model> {
    let id = item.text(fields.id).trim();
    if id.is_empty() {
        return None;
    }
    let label = item.text("display_name").trim();
    let mut found = Model::new(provider, id, if label.is_empty() { id } else { label });
    found.window = positive(item.at(fields.window));
    let thinking = item.at("capabilities").at("thinking");
    found.capabilities = Some(Capabilities {
        reasoning: thinking.at("supported") == &Value::Bool(true) || adaptive(item),
        adaptive_thinking: adaptive(item),
        max_output_tokens: positive(item.at("max_tokens")),
        auto_compact_token_limit: positive(item.at("auto_compact_token_limit")),
        effective_context_window_percent: positive(item.at("effective_context_window_percent")),
        reasoning_levels: levels(item),
        endpoints: Vec::new(),
        ..Capabilities::default()
    });
    Some(found)
}
