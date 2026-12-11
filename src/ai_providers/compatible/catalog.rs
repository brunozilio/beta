use super::ID;
use crate::ai_providers::jv::Jv;
use crate::ai_providers::support::items;
use crate::ai_providers::wires::catalog::positive;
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
mod tests {
    use super::page;

    #[test]
    fn chat_models_are_listed_with_their_window_and_the_others_are_left_out() {
        let listed = json::parse(
            r#"{"data":[
                {"id":"gpt-5.5"},
                {"id":"qwen/qwen-3-coder","context_length":262144},
                {"id":"text-embedding-3-large"},
                {"id":"whisper-1"},
                {"id":" "}
            ]}"#,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let models = page(&listed).unwrap_or_else(|e| panic!("{e}")).models;
        let ids: Vec<&str> = models.iter().map(|model| model.id.as_str()).collect();
        assert_eq!(ids, ["compatible:gpt-5.5", "compatible:qwen/qwen-3-coder"]);
        assert_eq!(models[0].window, None);
        assert_eq!(models[1].window, Some(262_144));
    }

    #[test]
    fn an_answer_without_a_model_list_says_so() {
        let error = page(&json::Value::Null).err().unwrap_or_default();
        assert!(error.contains("`data`"), "{error}");
    }
}
