use super::ID;
use builtin::ai_providers::jv::Jv;
use builtin::ai_providers::support::items;
use builtin::ai_providers::wires::catalog::positive;
use json::Value;
use sdk::{Capabilities, Model, Page};

fn model_of(item: &Value) -> Option<Model> {
    let id = item.text("id").trim();
    let picked = item.at("model_picker_enabled") != &Value::Bool(false)
        || item.at("policy").text("state") == "enabled";
    let kind = item.at("capabilities").at("type");
    let chats = kind.as_str().is_none_or(|kind| kind == "chat");
    if id.is_empty() || item.at("custom_model") == &Value::Bool(true) || !picked || !chats {
        return None;
    }
    let limits = item.at("capabilities").at("limits");
    let supports = item.at("capabilities").at("supports");
    let label = item.text("name").trim();
    let mut found = Model::new(ID, id, if label.is_empty() { id } else { label });
    found.window = positive(limits.at("max_context_window_tokens"));
    let levels: Vec<String> = supports
        .list("reasoning_effort")
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    let flag = |key: &str| supports.at(key) == &Value::Bool(true);
    found.capabilities = Some(Capabilities {
        reasoning: !levels.is_empty()
            || flag("reasoning_effort")
            || flag("thinking")
            || flag("adaptive_thinking")
            || positive(supports.at("max_thinking_budget")).is_some(),
        adaptive_thinking: flag("adaptive_thinking"),
        max_output_tokens: positive(limits.at("max_output_tokens")),
        reasoning_levels: levels,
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
