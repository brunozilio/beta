use super::ID;
use crate::ai_providers::jv::Jv;
use crate::ai_providers::support::items;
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
    crate::ai_providers::wires::catalog::positive(&found)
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
mod tests {
    use crate::ai_providers::grok::Grok;
    use crate::ai_providers::grok::testing::signed_in;
    use crate::ai_providers::support::host::{Env, FakeHost};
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
}
