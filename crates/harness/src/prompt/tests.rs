use super::{Prompt, system};
use sdk::Agent;
use testkit::PROMPTS;

struct Helper;

impl Agent for Helper {
    fn name(&self) -> &'static str {
        "helper"
    }

    fn description(&self) -> &'static str {
        "Helps"
    }

    fn instructions(&self) -> &'static str {
        "You help."
    }
}

#[test]
fn only_an_agent_handed_a_task_is_told_that_agent_messages_are_not_approval() {
    let agent = Helper;
    let mut prompt = Prompt {
        root: "/work",
        context: "",
        helpers: &[],
        skills: &[],
        delegated: false,
        style: "",
        language: "",
        background: false,
        texts: &PROMPTS,
    };
    assert!(!system(&agent, &prompt).contains(PROMPTS.delegated));
    prompt.delegated = true;
    assert!(system(&agent, &prompt).ends_with(PROMPTS.delegated));
}

#[test]
fn a_chosen_language_follows_the_style_and_none_adds_nothing() {
    let agent = Helper;
    let mut prompt = Prompt {
        root: "/work",
        context: "",
        helpers: &[],
        skills: &[],
        delegated: false,
        style: "Be brief.",
        language: "",
        background: false,
        texts: &PROMPTS,
    };
    assert!(!system(&agent, &prompt).contains(PROMPTS.language));
    prompt.language = "Portuguese";
    let told = format!("Be brief.\n\n{} Portuguese.", PROMPTS.language);
    assert!(system(&agent, &prompt).contains(&told));
}
