mod advisor;
mod compaction;
mod conversation;
mod small_model;

pub use advisor::{ADVISOR, ADVISOR_GUIDANCE, ADVISOR_OFF};
pub use compaction::{CONTINUES, FULL, OVERFLOWED, SUMMARIZE, SUMMARIZER};
pub use conversation::{BACKGROUND, DELEGATED};
use sdk::Prompts;
pub use small_model::{COMMANDER, FETCHED, NAMER, OBSERVER, RECAP, SUGGESTER};

pub fn standard() -> Prompts {
    Prompts {
        language: conversation::LANGUAGE,
    }
}
