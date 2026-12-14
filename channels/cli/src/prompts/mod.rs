mod advisor;
mod compaction;
mod conversation;
mod small_model;

pub use compaction::{CONTINUES, FULL, OVERFLOWED, SUMMARIZE, SUMMARIZER};
pub use conversation::{BACKGROUND, DELEGATED};
use sdk::Prompts;
pub use small_model::{COMMANDER, NAMER, OBSERVER, RECAP, SUGGESTER};

pub fn standard() -> Prompts {
    Prompts {
        advisor_guidance: advisor::ADVISOR_GUIDANCE,
        advisor_off: advisor::ADVISOR_OFF,
        fetched: small_model::FETCHED,
        language: conversation::LANGUAGE,
        advisor: advisor::ADVISOR,
    }
}
