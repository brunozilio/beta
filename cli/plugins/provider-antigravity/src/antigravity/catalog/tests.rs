use crate::antigravity::Antigravity;
use crate::antigravity::testing::{env, signed_in};
use builtin::ai_providers::support::host::{header, keyed};
use json::Value;
use sdk::{Config, Provider};

fn page(config: &Config, value: &str) -> Vec<sdk::Model> {
    let parsed = json::parse(value).unwrap_or(Value::Null);
    Antigravity
        .page(&env().ctx(), config, &parsed)
        .map(|page| page.models)
        .unwrap_or_default()
}

#[test]
fn an_empty_catalog_falls_back_to_the_known_models() {
    let env = env();
    let config = signed_in();
    for value in [r#"{"models":{}}"#, "{}"] {
        let listed = page(&config, value);
        assert!(listed.is_empty());
        let found = Antigravity.finish(&env.ctx(), &config, listed).unwrap();
        assert_eq!(found.len(), 7);
    }
}

#[test]
fn the_catalog_is_asked_for_the_accounts_project() {
    let mut config = signed_in();
    if let Some(auth) = config.auth.as_mut() {
        auth.access_token = "tok".to_string();
    }
    let call = Antigravity
        .catalog(&env().ctx(), &config, "")
        .ok()
        .flatten()
        .unwrap_or_else(|| panic!("no call"));
    assert_eq!(
        call.url,
        "https://daily-cloudcode-pa.googleapis.com/v1internal:fetchAvailableModels"
    );
    assert_eq!(call.body.as_deref(), Some(r#"{"project":"proj-1"}"#));
    assert_eq!(header(&call.headers, "authorization"), Some("Bearer tok"));
}

#[test]
fn a_map_of_models_lists_ids_names_and_limits_without_the_editors_own() {
    let models = page(
        &signed_in(),
        r#"{"models":{"gemini-3.8-flash-high":{"displayName":"Gemini 3.8 Flash (High)","maxTokens":1048576,"maxOutputTokens":65536},"claude-opus-5-5-high":{"displayName":"Claude Opus 5.5"},"chat_20706":{},"tab_flash_lite_preview":{},"gemini-3-pro-image":{}}}"#,
    );
    let mut ids: Vec<&str> = models.iter().map(|m| m.id.as_str()).collect();
    ids.sort_unstable();
    assert_eq!(
        ids,
        vec![
            "antigravity:claude-opus-5-5-high",
            "antigravity:gemini-3.8-flash-high"
        ]
    );
    let gemini = models
        .iter()
        .find(|m| m.id.ends_with(":gemini-3.8-flash-high"))
        .unwrap_or_else(|| panic!("missing"));
    assert_eq!(gemini.label, "Gemini 3.8 Flash (High)");
    assert_eq!(gemini.window, Some(1_048_576));
    assert_eq!(
        gemini
            .capabilities
            .as_ref()
            .and_then(|c| c.max_output_tokens),
        Some(65_536)
    );
}

#[test]
fn a_list_of_models_is_read_too() {
    let models = page(
        &signed_in(),
        r#"{"models":[{"name":"models/gpt-oss-120b-medium"}]}"#,
    );
    assert_eq!(models[0].id, "antigravity:gpt-oss-120b-medium");
    assert!(
        models[0]
            .capabilities
            .as_ref()
            .is_some_and(|c| !c.reasoning)
    );
    assert!(page(&signed_in(), "{}").is_empty());
}

#[test]
fn a_gemini_api_key_lists_the_gemini_models_page_by_page() {
    let gemini = keyed("AIza-1");
    let env = env();
    let first = Antigravity
        .catalog(&env.ctx(), &gemini, "")
        .ok()
        .flatten()
        .unwrap_or_else(|| panic!("no call"));
    assert_eq!(
        first.url,
        "https://generativelanguage.googleapis.com/v1beta/models?pageSize=1000"
    );
    assert_eq!(header(&first.headers, "x-goog-api-key"), Some("AIza-1"));
    assert_eq!(header(&first.headers, "accept"), Some("application/json"));
    let second = Antigravity
        .catalog(&env.ctx(), &gemini, "t 2")
        .ok()
        .flatten()
        .unwrap_or_else(|| panic!("no call"));
    assert!(second.url.ends_with("models?pageSize=1000&pageToken=t%202"));
    let listed = json::parse(
        r#"{"models":[{"name":"models/gemini-4-neon","displayName":"Gemini 4 Neon","inputTokenLimit":1048576,"outputTokenLimit":65536,"thinking":true,"supportedGenerationMethods":["generateContent","streamGenerateContent"]},{"name":"models/gemini-embedding-2","supportedGenerationMethods":["embedContent"]},{"name":"models/gemini-3.1-flash-lite-image","supportedGenerationMethods":["streamGenerateContent"]},{"name":"models/gemma-4","supportedGenerationMethods":["streamGenerateContent"]}],"nextPageToken":"t2"}"#,
    )
    .unwrap_or(Value::Null);
    let found = Antigravity
        .page(&env.ctx(), &gemini, &listed)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(found.next.as_deref(), Some("t2"));
    assert_eq!(found.models.len(), 1);
    assert_eq!(
        (found.models[0].label.as_str(), found.models[0].window),
        ("Gemini 4 Neon", Some(1_048_576))
    );
    assert!(found.models[0].id.ends_with(":gemini-4-neon"));
    assert!(Antigravity.page(&env.ctx(), &gemini, &Value::Null).is_err());
    let none = Antigravity.finish(&env.ctx(), &gemini, Vec::new()).unwrap();
    assert!(none.is_empty());
}
