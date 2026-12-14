use super::{Prompt, system};
use sdk::Agent;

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
fn the_style_follows_the_agent_and_its_workspace_and_none_adds_nothing() {
    let mut prompt = Prompt {
        root: "/work",
        helpers: &[],
        skills: &[],
        style: "Be brief.",
    };
    let told = "You help.\n\nThe workspace is /work.";
    assert_eq!(system(&Helper, &prompt), format!("{told}\n\nBe brief."));
    prompt.style = "";
    assert_eq!(system(&Helper, &prompt), told);
}
