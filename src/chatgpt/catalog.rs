use super::ID;
use builtin::ai_providers::jv::Jv;
use builtin::ai_providers::support::{items, reasoning};
use builtin::ai_providers::wires::catalog::{Fields, levels, model};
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
mod tests;
