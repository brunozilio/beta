use super::ID;
use super::encode::{key_headers, signed};
use builtin::ai_providers::jv::Jv;
use builtin::ai_providers::support::oauth::component;
use builtin::ai_providers::support::{items, root, text_field, with_accept_json};
use builtin::ai_providers::wires::catalog::positive;
use builtin::obj;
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
    let label = text_field(item, "displayName").unwrap_or_else(|| id.to_string());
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
    let label = text_field(item, "displayName").unwrap_or_else(|| id.to_string());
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
        let headers = with_accept_json(key_headers(config));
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
        let next = text_field(value, "nextPageToken");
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
mod tests;
