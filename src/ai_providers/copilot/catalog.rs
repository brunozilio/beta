use super::ID;
use crate::ai_providers::jv::Jv;
use crate::ai_providers::support::items;
use crate::ai_providers::wires::catalog::positive;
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
        endpoints: item
            .list("supported_endpoints")
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
        ..Capabilities::default()
    });
    Some(found)
}

pub fn page(value: &Value) -> Result<Page, String> {
    let models = items(value, "data")?.iter().filter_map(model_of).collect();
    Ok(Page { models, next: None })
}

#[cfg(test)]
mod tests {
    use crate::ai_providers::copilot::Copilot;
    use crate::ai_providers::copilot::testing::levels;
    use crate::ai_providers::support::host::{Env, FakeHost};
    use json::Value;
    use sdk::{Config, Model, Provider};

    fn listed(page: &str) -> Vec<Model> {
        let env = Env::new(Copilot.settings(), FakeHost::default());
        Copilot
            .page(
                &env.ctx(),
                &Config::default(),
                &json::parse(page).unwrap_or(Value::Null),
            )
            .unwrap_or_default()
            .models
    }

    #[test]
    fn an_entry_gives_its_window_limits_effort_and_apis() {
        let entry = r#"{"data":[{"id":"gpt-5","name":"GPT-5","model_picker_enabled":true,"capabilities":{"type":"chat","limits":{"max_context_window_tokens":400000,"max_output_tokens":128000},"supports":{"tool_calls":true,"reasoning_effort":["low","medium","high"]}},"supported_endpoints":["/chat/completions","/responses"]}]}"#;
        let found = listed(entry)
            .pop()
            .unwrap_or_else(|| Model::new("", "", ""));
        assert_eq!(
            (found.id.as_str(), found.label.as_str(), found.window),
            ("copilot:gpt-5", "GPT-5", Some(400_000))
        );
        let caps = found.capabilities.unwrap_or_default();
        assert!(caps.reasoning);
        assert_eq!(
            (caps.max_output_tokens, caps.reasoning_levels.len()),
            (Some(128_000), 3)
        );
        assert_eq!(caps.endpoints, levels(&["/chat/completions", "/responses"]));
    }

    #[test]
    fn the_picker_hides_custom_disabled_and_non_chat_models() {
        let hidden = r#"{"data":[{"id":"c","custom_model":true},{"id":"d","model_picker_enabled":false,"policy":{"state":"unconfigured"}},{"id":"e","capabilities":{"type":"embeddings"}},{"id":""}]}"#;
        assert!(listed(hidden).is_empty());
        let enabled = listed(
            r#"{"data":[{"id":"o","model_picker_enabled":false,"policy":{"state":"enabled"}}]}"#,
        );
        assert_eq!(
            enabled
                .iter()
                .map(|model| model.label.as_str())
                .collect::<Vec<_>>(),
            vec!["o"]
        );
        let page = listed(
            r#"{"data":[{"id":"claude-sonnet-4.5","name":"Claude Sonnet 4.5"},{"id":"x","custom_model":true}]}"#,
        );
        assert_eq!(
            page.iter()
                .map(|model| model.id.as_str())
                .collect::<Vec<_>>(),
            vec!["copilot:claude-sonnet-4.5"]
        );
    }
}
