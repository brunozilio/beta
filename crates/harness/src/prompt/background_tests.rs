use super::{Prompt, system};
use sdk::Agent;
use testkit::PROMPTS;

struct Main;

impl Agent for Main {
    fn name(&self) -> &'static str {
        "main"
    }

    fn description(&self) -> &'static str {
        "Works"
    }

    fn instructions(&self) -> &'static str {
        "You work."
    }
}

#[test]
fn only_a_background_session_is_told_how_to_say_where_its_job_stands() {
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
    assert!(!system(&Main, &prompt).contains(PROMPTS.background));
    prompt.background = true;
    assert!(system(&Main, &prompt).contains(PROMPTS.background));
}
