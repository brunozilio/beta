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

pub fn helpers(title: &str, helpers: &[&dyn Agent]) -> String {
    let items: Vec<(&str, &str)> = helpers
        .iter()
        .map(|each| (each.name(), each.description()))
        .collect();
    listing(title, &items)
}

pub fn skills(title: &str, skills: &[&dyn Skill]) -> String {
    let items: Vec<(&str, &str)> = skills
        .iter()
        .map(|each| (each.name(), each.description()))
        .collect();
    listing(title, &items)
}

pub struct Prompt<'a> {
    pub root: &'a str,
    pub helpers: &'a [&'a dyn Agent],
    pub skills: &'a [&'a dyn Skill],
    pub style: &'a str,
    pub language: &'a str,
    pub texts: &'a Prompts,
}

pub fn system(agent: &dyn Agent, prompt: &Prompt) -> String {
    format!(
        "{}{}{}{}{}",
        base(agent, prompt.root),
        section(prompt.style),
        language(prompt.texts.language, prompt.language),
        helpers(crate::notes::AGENTS_HEADING, prompt.helpers),
        skills(crate::notes::SKILLS_HEADING, prompt.skills),
    )
}

#[cfg(test)]
mod tests;
