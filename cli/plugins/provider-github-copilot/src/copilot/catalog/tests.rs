use crate::copilot::Copilot;
use builtin::ai_providers::support::host::{Env, FakeHost};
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
