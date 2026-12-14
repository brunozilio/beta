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
fn a_chosen_language_follows_the_style_and_none_adds_nothing() {
    let agent = Helper;
    let mut prompt = Prompt {
        root: "/work",
        helpers: &[],
        skills: &[],
        style: "Be brief.",
        language: "",
        texts: &PROMPTS,
    };
    assert!(!system(&agent, &prompt).contains(PROMPTS.language));
    prompt.language = "Portuguese";
    let told = format!("Be brief.\n\n{} Portuguese.", PROMPTS.language);
    assert!(system(&agent, &prompt).contains(&told));
}
