use super::encode::{key_headers, signed};
use super::{ID, text_of};
use crate::jv::Jv;
use crate::obj;
use crate::support::oauth::component;
use crate::support::{items, pair, root};
use crate::wires::catalog::positive;
use json::Value;
use sdk::{Call, Capabilities, Config, Ctx, Model, Page};

const NOT_TEXT: [&str; 5] = ["image", "tts", "audio", "embedding", "live"];

fn model_of(given: &str, item: &Value) -> Option<Model> {
    let mut id = given.trim();
    while let Some(rest) = id.strip_prefix("models/") {
        id = rest;
    }
    if id.is_empty() || id.starts_with("chat_") || id.starts_with("tab_") || id.contains("image") {
        return None;
    }
    let label = text_of(item.at("displayName")).unwrap_or_else(|| id.to_string());
    let mut found = Model::new(ID, id, &label);
    found.window = positive(item.at("maxTokens")).or_else(|| positive(item.at("inputTokenLimit")));
    found.capabilities = Some(Capabilities {
        reasoning: !id.starts_with("gpt-oss"),
        max_output_tokens: positive(item.at("maxOutputTokens"))
            .or_else(|| positive(item.at("outputTokenLimit"))),
        ..Capabilities::default()
    });
    Some(found)
}

fn generating(item: &Value) -> Option<Model> {
    let methods = item.list("supportedGenerationMethods");
    let name = item.text("name");
    let id = name.strip_prefix("models/").unwrap_or(name);
    let streams = methods
        .iter()
        .any(|method| method.as_str() == Some("streamGenerateContent"));
    if !id.starts_with("gemini-") || !streams || NOT_TEXT.iter().any(|part| id.contains(part)) {
        return None;
    }
    let label = text_of(item.at("displayName")).unwrap_or_else(|| id.to_string());
    let mut found = Model::new(ID, id, &label);
    found.window = positive(item.at("inputTokenLimit"));
    found.capabilities = Some(Capabilities {
        reasoning: item.at("thinking") == &Value::Bool(true),
        max_output_tokens: positive(item.at("outputTokenLimit")),
        ..Capabilities::default()
    });
    Some(found)
}

pub fn call(ctx: &Ctx, config: &Config, after: &str) -> Call {
    if config.keyed() {
        let query = if after.is_empty() {
            "pageSize=1000".to_string()
        } else {
            format!("pageSize=1000&pageToken={}", component(after))
        };
        let mut headers: Vec<(String, String)> = key_headers(config)
            .into_iter()
            .filter(|(name, _)| name != "accept")
            .collect();
        headers.push(pair("accept", "application/json"));
        return Call {
            url: format!(
                "{}/models?{query}",
                root(config, ctx.settings.get("gemini_api"))
            ),
            headers,
            body: None,
        };
    }
    Call {
        url: format!(
            "{}/v1internal:fetchAvailableModels",
            root(config, ctx.settings.get("api"))
        ),
        headers: signed(ctx, config.access_token()),
        body: Some(obj! { "project" => config.account() }.to_json()),
    }
}

pub fn page(config: &Config, value: &Value) -> Result<Page, String> {
    if config.keyed() {
        let listed = items(value, "models")
            .map_err(|_| "the Gemini model list has no models; check the key".to_string())?;
        let next = text_of(value.at("nextPageToken"));
        let models = listed.iter().filter_map(generating).collect();
        return Ok(Page { models, next });
    }
    let models = match value.at("models") {
        Value::Array(listed) => listed
            .iter()
            .filter_map(|item| {
                let id = item
                    .at("id")
                    .as_str()
                    .or_else(|| item.at("name").as_str())?;
                model_of(id, item)
            })
            .collect(),
        Value::Object(entries) => entries
            .iter()
            .filter_map(|(id, item)| model_of(id, item))
            .collect(),
        _ => Vec::new(),
    };
    Ok(Page { models, next: None })
}

pub fn finish(ctx: &Ctx, config: &Config, models: Vec<Model>) -> Vec<Model> {
    if config.keyed() || !models.is_empty() {
        return models;
    }
    ctx.settings
        .words("fallback_models")
        .iter()
        .filter_map(|id| model_of(id, &Value::Null))
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::antigravity::Antigravity;
    use crate::antigravity::testing::{env, signed_in};
    use crate::support::host::{header, keyed};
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
            let found = Antigravity.finish(&env.ctx(), &config, listed);
            assert_eq!(found.len(), 7);
        }
        assert!(Antigravity.routing().serves_all);
    }

    #[test]
    fn the_catalog_is_asked_for_the_accounts_project() {
        let mut config = signed_in();
        if let Some(auth) = config.auth.as_mut() {
            auth.access_token = "tok".to_string();
        }
        let call = Antigravity
            .catalog(&env().ctx(), &config, "")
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
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(
            first.url,
            "https://generativelanguage.googleapis.com/v1beta/models?pageSize=1000"
        );
        assert_eq!(header(&first.headers, "x-goog-api-key"), Some("AIza-1"));
        assert_eq!(header(&first.headers, "accept"), Some("application/json"));
        let second = Antigravity
            .catalog(&env.ctx(), &gemini, "t 2")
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
        let none = Antigravity.finish(&env.ctx(), &gemini, Vec::new());
        assert!(none.is_empty());
    }
}
