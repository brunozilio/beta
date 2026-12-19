use super::ID;
use builtin::ai_providers::jv::Jv;
use builtin::ai_providers::support::items;
use builtin::ai_providers::wires::catalog::positive;
use json::Value;
use sdk::{Model, Page};

const SKIPPED: [&str; 7] = [
    "embedding",
    "moderation",
    "whisper",
    "tts",
    "dall-e",
    "image",
    "transcribe",
];

fn window_of(item: &Value) -> Option<u64> {
    ["context_length", "context_window", "max_model_len"]
        .into_iter()
        .find_map(|field| positive(item.at(field)))
}

fn model_of(item: &Value) -> Option<Model> {
    let id = item.text("id").trim();
    let lower = id.to_lowercase();
    if id.is_empty() || SKIPPED.iter().any(|part| lower.contains(part)) {
        return None;
    }
    let mut found = Model::new(ID, id, id);
    found.window = window_of(item);
    Some(found)
}

pub fn page(value: &Value) -> Result<Page, String> {
    let models = items(value, "data")?.iter().filter_map(model_of).collect();
    Ok(Page { models, next: None })
}

#[cfg(test)]
mod tests;
