mod advisor;
mod compaction;
mod conversation;
mod small_model;

pub use conversation::{BACKGROUND, DELEGATED};
use sdk::Prompts;

pub fn standard() -> Prompts {
    Prompts {
        delegated: "",
        forked: conversation::FORKED,
        read_only: conversation::READ_ONLY,
        aside: conversation::ASIDE,
        aside_tools: conversation::ASIDE_TOOLS,
        woken: conversation::WOKEN,
        full: conversation::FULL,
        overflowed: conversation::OVERFLOWED,
        masked: conversation::MASKED,
        hidden: conversation::HIDDEN,
        turns: conversation::TURNS,
        stopped: conversation::STOPPED,
        heard: conversation::HEARD,
        detached: conversation::DETACHED,
        detached_report: conversation::DETACHED_REPORT,
        agents_heading: conversation::AGENTS_HEADING,
        skills_heading: conversation::SKILLS_HEADING,
        shell_ran: conversation::SHELL_RAN,
        summarizer: compaction::SUMMARIZER,
        summarize: compaction::SUMMARIZE,
        continues: compaction::CONTINUES,
        advisor_guidance: advisor::ADVISOR_GUIDANCE,
        advisor_off: advisor::ADVISOR_OFF,
        widened: conversation::WIDENED,
        fetched: small_model::FETCHED,
        mode: conversation::MODE,
        language: conversation::LANGUAGE,
        background: "",
        advisor: advisor::ADVISOR,
        namer: small_model::NAMER,
        recap: small_model::RECAP,
        suggester: small_model::SUGGESTER,
        commander: small_model::COMMANDER,
        observer: small_model::OBSERVER,
    }
}
