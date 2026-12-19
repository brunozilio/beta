use crate::grok::Grok;
use crate::grok::testing::signed_in;
use builtin::ai_providers::support::host::{Env, FakeHost};
use json::Value;
use sdk::Provider;

fn page(text: &str) -> Vec<sdk::Model> {
    let env = Env::new(Grok.settings(), FakeHost::default());
    let value = json::parse(text).unwrap_or(Value::Null);
    let models = Grok
        .page(&env.ctx(), &signed_in(), &value)
        .map(|page| page.models)
        .unwrap_or_default();
    Grok.finish(&env.ctx(), &signed_in(), models)
        .unwrap_or_default()
}

fn levels(model: &sdk::Model) -> Vec<String> {
    model
        .capabilities
        .as_ref()
        .map(|caps| caps.reasoning_levels.clone())
        .unwrap_or_default()
}

#[test]
fn the_catalog_keeps_grok_chat_models_with_their_largest_window_newest_id_first() {
    let models = page(
        r#"{"data":[{"id":"grok-4.6","context_windows":[256000,500000]},{"id":"grok-4.20-0309-non-reasoning","context_window":2000000},{"id":"grok-imagine-image"},{"id":"grok-composer-2.5-fast","supports_reasoning_effort":false},{"id":"other-model"}]}"#,
    );
    let ids: Vec<&str> = models.iter().map(|model| model.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "grok:grok-composer-2.5-fast",
            "grok:grok-4.6",
            "grok:grok-4.20-0309-non-reasoning"
        ]
    );
    let reasoning: Vec<bool> = models
        .iter()
        .map(|model| model.capabilities.as_ref().is_some_and(|c| c.reasoning))
        .collect();
    assert_eq!(reasoning, vec![false, true, false]);
    assert_eq!(
        (models[1].window, models[2].window),
        (Some(500_000), Some(2_000_000))
    );
    let env = Env::new(Grok.settings(), FakeHost::default());
    let call = Grok
        .catalog(&env.ctx(), &signed_in(), "")
        .unwrap_or_default()
        .unwrap_or_else(|| panic!("no call"));
    assert_eq!(call.url, "https://api.x.ai/v1/models");
    assert!(Grok.page(&env.ctx(), &signed_in(), &Value::Null).is_err());
}

#[test]
fn the_provider_declares_the_levels_each_family_offers() {
    let models = page(
        r#"{"data":[{"id":"grok-4.6"},{"id":"grok-4.5","supports_reasoning_effort":false},{"id":"grok-code","supports_reasoning_effort":true},{"id":"grok-2"}]}"#,
    );
    let find = |id: &str| {
        models
            .iter()
            .find(|model| model.bare_id() == id)
            .cloned()
            .unwrap_or_else(|| panic!("{id} missing"))
    };
    assert_eq!(
        levels(&find("grok-4.6")),
        ["low", "medium", "high", "xhigh"]
    );
    assert_eq!(levels(&find("grok-4.5")), ["low", "medium", "high"]);
    let code = find("grok-code");
    assert!(
        code.capabilities
            .is_some_and(|c| c.reasoning && c.reasoning_levels.is_empty())
    );
    assert!(levels(&find("grok-2")).is_empty());
}
