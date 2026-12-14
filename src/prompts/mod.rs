mod advisor;
mod compaction;
mod conversation;
mod small_model;

pub use conversation::{BACKGROUND, DELEGATED};
use sdk::Prompts;

pub fn standard() -> Prompts {
    Prompts {
        summarizer: compaction::SUMMARIZER,
        summarize: compaction::SUMMARIZE,
        advisor_guidance: advisor::ADVISOR_GUIDANCE,
        advisor_off: advisor::ADVISOR_OFF,
        fetched: small_model::FETCHED,
        language: conversation::LANGUAGE,
        advisor: advisor::ADVISOR,
        namer: small_model::NAMER,
        recap: small_model::RECAP,
        suggester: small_model::SUGGESTER,
        commander: small_model::COMMANDER,
        observer: small_model::OBSERVER,
    }
}
