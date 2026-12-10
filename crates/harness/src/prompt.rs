use sdk::{Agent, Mode, Prompts, Skill};

fn listing(title: &str, items: &[(&str, &str)]) -> String {
    if items.is_empty() {
        return String::new();
    }
    let lines: Vec<String> = items
        .iter()
        .map(|(name, about)| format!("- {name}: {about}"))
        .collect();
    format!("\n\n{title}\n{}", lines.join("\n"))
}

fn section(text: &str) -> String {
    if text.is_empty() {
        String::new()
    } else {
        format!("\n\n{text}")
    }
}

pub fn base(agent: &dyn Agent, mode: &dyn Mode, root: &str) -> String {
    format!(
        "{}\n\nThe workspace is {root}.{}",
        agent.instructions(),
        section(mode.instructions())
    )
}

pub fn helpers(title: &str, helpers: &[Box<dyn Agent>]) -> String {
    let items: Vec<(&str, &str)> = helpers
        .iter()
        .map(|each| (each.name(), each.description()))
        .collect();
    listing(title, &items)
}

pub fn skills(title: &str, skills: &[Box<dyn Skill>]) -> String {
    let items: Vec<(&str, &str)> = skills
        .iter()
        .map(|each| (each.name(), each.description()))
        .collect();
    listing(title, &items)
}

pub struct Prompt<'a> {
    pub root: &'a str,
    pub context: &'a str,
    pub helpers: &'a [Box<dyn Agent>],
    pub skills: &'a [Box<dyn Skill>],
    pub delegated: bool,
    pub style: &'a str,
    pub advisor: bool,
    pub texts: &'a Prompts,
}

pub fn system(agent: &dyn Agent, mode: &dyn Mode, prompt: &Prompt) -> String {
    let texts = prompt.texts;
    format!(
        "{}{}{}{}{}{}{}",
        base(agent, mode, prompt.root),
        section(prompt.style),
        section(prompt.context),
        helpers(texts.agents_heading, prompt.helpers),
        skills(texts.skills_heading, prompt.skills),
        section(if prompt.advisor {
            texts.advisor_guidance
        } else {
            ""
        }),
        section(if prompt.delegated {
            texts.delegated
        } else {
            ""
        })
    )
}

#[cfg(test)]
mod tests {
    use super::{Prompt, system};
    use sdk::{Agent, Attempt, Decision, Mode};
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

    struct Free;

    impl Mode for Free {
        fn name(&self) -> &'static str {
            "free"
        }

        fn footer(&self) -> &'static str {
            "free"
        }

        fn decide(&self, _attempt: &Attempt) -> Decision {
            Decision::Allow
        }
    }

    #[test]
    fn only_an_agent_handed_a_task_is_told_that_agent_messages_are_not_approval() {
        let (agent, mode) = (Helper, Free);
        let mut prompt = Prompt {
            root: "/work",
            context: "",
            helpers: &[],
            skills: &[],
            delegated: false,
            style: "",
            advisor: false,
            texts: &PROMPTS,
        };
        assert!(!system(&agent, &mode, &prompt).contains(PROMPTS.delegated));
        prompt.delegated = true;
        assert!(system(&agent, &mode, &prompt).ends_with(PROMPTS.delegated));
    }
}
