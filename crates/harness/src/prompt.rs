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
    pub texts: &'a Prompts,
}

pub fn system(agent: &dyn Agent, prompt: &Prompt) -> String {
    let texts = prompt.texts;
    format!(
        "{}{}{}{}{}{}{}{}",
        base(agent, prompt.root),
        section(prompt.style),
        language(texts.language, prompt.language),
        section(if prompt.background {
            texts.background
        } else {
            ""
        }),
        section(prompt.context),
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
mod tests;

#[cfg(test)]
mod background_tests;
