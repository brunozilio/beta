mod advisor;
mod compaction;
mod context;
mod conversation;
mod small_model;

use sdk::Prompts;

pub fn standard() -> Prompts {
    Prompts {
        delegated: conversation::DELEGATED,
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
        mode: conversation::MODE,
        language: conversation::LANGUAGE,
        background: conversation::BACKGROUND,
        advisor: advisor::ADVISOR,
        namer: small_model::NAMER,
        recap: small_model::RECAP,
        suggester: small_model::SUGGESTER,
        commander: small_model::COMMANDER,
        observer: small_model::OBSERVER,
        context_file: context::CONTEXT_FILE,
        context_path: context::CONTEXT_PATH,
        context_loaded: context::CONTEXT_LOADED,
        context_invalid: context::CONTEXT_INVALID,
        context_refused: context::CONTEXT_REFUSED,
    }
}
