use super::ID;
use crate::ai_providers::jv::Jv;
use crate::ai_providers::support::{items, reasoning};
use crate::ai_providers::wires::catalog::{Fields, levels, model};
use json::Value;
use sdk::{Capabilities, Config, Model, Page};

const REASONING: [&str; 5] = ["o1", "o3", "o4", "gpt-5", "gpt-6"];
const LEVELS: [&str; 4] = ["low", "medium", "high", "xhigh"];
const NOT_CHAT: [&str; 11] = [
    "audio",
    "realtime",
    "tts",
    "transcribe",
    "image",
    "search",
    "embedding",
    "moderation",
    "instruct",
    "dall-e",
    "whisper",
];

fn owned(slug: &str) -> bool {
    slug.starts_with("gpt-") || ["o1", "o3", "o4"].iter().any(|each| slug.starts_with(each))
}

fn reasons(slug: &str) -> bool {
    let lower = slug.to_lowercase();
    owned(slug) && REASONING.iter().any(|each| lower.starts_with(each))
}

fn levels_all() -> Vec<String> {
    LEVELS.iter().map(|level| (*level).to_string()).collect()
}

fn listed(item: &Value) -> Option<Model> {
    let id = item.text("id");
    if !owned(id) || NOT_CHAT.iter().any(|part| id.contains(part)) {
        return None;
    }
    let mut found = Model::new(ID, id, id);
    let thinks = reasons(id);
    found.capabilities = Some(Capabilities {
        reasoning: thinks,
        reasoning_levels: if thinks { levels_all() } else { Vec::new() },
        ..Capabilities::default()
    });
    Some(found)
}

pub fn page(config: &Config, value: &Value) -> Result<Page, String> {
    if config.keyed() {
        let models = items(value, "data")?.iter().filter_map(listed).collect();
        return Ok(Page { models, next: None });
    }
    let fields = Fields {
        id: "slug",
        window: "context_window",
    };
    let mut models = Vec::new();
    for item in items(value, "models")? {
        if item.text("visibility") == "hide" {
            continue;
        }
        let Some(mut found) = model(ID, item, &fields) else {
            continue;
        };
        let listed = !levels(item).is_empty();
        if !listed && reasons(found.bare_id()) {
            let caps = found.capabilities.get_or_insert_with(Default::default);
            caps.reasoning_levels = levels_all();
        }
        reasoning(&mut found, listed);
        models.push(found);
    }
    Ok(Page { models, next: None })
}

#[cfg(test)]
mod tests {
    use crate::ai_providers::chatgpt::Chatgpt;
    use crate::ai_providers::chatgpt::testing::env;
    use crate::ai_providers::support::host::{header, keyed, subscription};
    use json::Value;
    use sdk::{Config, Provider};

    fn page(config: &Config, text: &str) -> Result<Vec<sdk::Model>, String> {
        let value = json::parse(text).unwrap_or(Value::Null);
        Chatgpt
            .page(&env().ctx(), config, &value)
            .map(|page| page.models)
    }

    fn levels(model: &sdk::Model) -> Vec<String> {
        model
            .capabilities
            .as_ref()
            .map(|caps| caps.reasoning_levels.clone())
            .unwrap_or_default()
    }

    #[test]
    fn the_catalog_reads_slugs_windows_and_levels_and_hides_hidden_models() {
        let config = subscription();
        let models = page(
            &config,
            r#"{"models":[{"slug":"gpt-test","display_name":"GPT Test","context_window":400000,"auto_compact_token_limit":272000,"effective_context_window_percent":95,"supported_reasoning_levels":[{"effort":"low"},{"effort":"high"}]},{"slug":"codex-auto-review","visibility":"hide"}]}"#,
        )
        .unwrap_or_default();
        assert_eq!(models.len(), 1);
        let first = &models[0];
        assert_eq!(first.id, "openai:gpt-test");
        assert_eq!(first.window, Some(400_000));
        let caps = first.capabilities.clone().unwrap_or_default();
        assert!(caps.reasoning);
        assert_eq!(caps.auto_compact_token_limit, Some(272_000));
        assert_eq!(caps.effective_context_window_percent, Some(95));
        assert_eq!(caps.reasoning_levels, vec!["low", "high"]);
        let call = Chatgpt
            .catalog(&env().ctx(), &config, "")
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(
            call.url,
            "https://chatgpt.com/backend-api/codex/models?client_version=0.172.0"
        );
        assert_eq!(
            header(&call.headers, "chatgpt-account-id"),
            Some("account-1")
        );
    }

    #[test]
    fn a_reasoning_family_without_listed_levels_offers_the_four_it_accepts() {
        let models = page(
            &subscription(),
            r#"{"models":[{"slug":"gpt-5.5"},{"slug":"gpt-4o"},{"slug":"codex-x"}]}"#,
        )
        .unwrap_or_default();
        let found: Vec<Vec<String>> = models.iter().map(levels).collect();
        let four: Vec<String> = ["low", "medium", "high", "xhigh"]
            .iter()
            .map(|level| (*level).to_string())
            .collect();
        assert_eq!(found, vec![four, Vec::new(), Vec::new()]);
        assert!(page(&subscription(), r#"{"data":[]}"#).is_err());
    }

    #[test]
    fn an_api_key_lists_the_vendors_chat_models() {
        let config = keyed("sk-proj-1");
        let call = Chatgpt
            .catalog(&env().ctx(), &config, "")
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(call.url, "https://api.openai.com/v1/models");
        assert_eq!(
            header(&call.headers, "authorization"),
            Some("Bearer sk-proj-1")
        );
        let listed = r#"{"object":"list","data":[{"id":"gpt-6"},{"id":"o4-mini"},{"id":"text-embedding-3-large"},{"id":"gpt-realtime"},{"id":"dall-e-3"},{"id":"gpt-image-1"}]}"#;
        let ids: Vec<String> = page(&config, listed)
            .unwrap_or_default()
            .iter()
            .map(|model| model.bare_id().to_string())
            .collect();
        assert_eq!(ids, vec!["gpt-6", "o4-mini"]);
        assert!(page(&subscription(), listed).is_err());
    }
}
