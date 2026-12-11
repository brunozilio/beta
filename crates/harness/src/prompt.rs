use sdk::{Agent, Prompts, Skill};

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

fn language(text: &str, language: &str) -> String {
    if language.is_empty() {
        String::new()
    } else {
        format!("\n\n{text} {language}.")
    }
}

pub fn base(agent: &dyn Agent, root: &str) -> String {
    format!("{}\n\nThe workspace is {root}.", agent.instructions())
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
    pub language: &'a str,
    pub background: bool,
    pub editing: &'a str,
    pub texts: &'a Prompts,
}

pub fn system(agent: &dyn Agent, prompt: &Prompt) -> String {
    let texts = prompt.texts;
    format!(
        "{}{}{}{}{}{}{}{}{}",
        base(agent, prompt.root),
        section(prompt.style),
        language(texts.language, prompt.language),
        section(if prompt.background {
            texts.background
        } else {
            ""
        }),
        section(prompt.context),
        section(prompt.editing),
        helpers(texts.agents_heading, prompt.helpers),
        skills(texts.skills_heading, prompt.skills),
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
            editing: "",
            texts: &PROMPTS,
        };
        assert!(!system(&agent, &prompt).contains(PROMPTS.delegated));
        prompt.delegated = true;
        assert!(system(&agent, &prompt).ends_with(PROMPTS.delegated));
    }

    #[test]
    fn the_context_file_paragraph_is_a_section_of_its_own_only_when_given() {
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
            editing: "",
            texts: &PROMPTS,
        };
        assert_eq!(
            system(&agent, &prompt),
            "You help.\n\nThe workspace is /work."
        );
        prompt.editing = "Your context is kept in a file.";
        assert!(system(&agent, &prompt).ends_with("/work.\n\nYour context is kept in a file."));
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
            editing: "",
            texts: &PROMPTS,
        };
        assert!(!system(&agent, &prompt).contains(PROMPTS.language));
        prompt.language = "Portuguese";
        let told = format!("Be brief.\n\n{} Portuguese.", PROMPTS.language);
        assert!(system(&agent, &prompt).contains(&told));
    }
}

#[cfg(test)]
mod background {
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
            editing: "",
            texts: &PROMPTS,
        };
        assert!(!system(&Main, &prompt).contains(PROMPTS.background));
        prompt.background = true;
        assert!(system(&Main, &prompt).contains(PROMPTS.background));
    }
}
