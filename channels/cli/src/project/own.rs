use super::allowed::{self, Allowed};
use super::frontmatter::{Document, write};
use sdk::{Agent, Attempt, Skill};

const LONGEST_NAME: usize = 64;
const LONGEST_DESCRIPTION: usize = 1024;

#[derive(Debug)]
pub struct OwnSkill {
    name: String,
    description: String,
    instructions: String,
    user_invocable: bool,
    allowed: Vec<Allowed>,
}

#[derive(Debug)]
pub struct OwnAgent {
    name: String,
    description: String,
    instructions: String,
    tools: Option<Vec<String>>,
    tier: Option<String>,
    effort: Option<String>,
    read_only: bool,
    model: Option<String>,
    skills: Option<Vec<String>>,
    subagents: Option<Vec<String>>,
}

impl Skill for OwnSkill {
    fn name(&self) -> &str {
        &self.name
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn instructions(&self) -> &str {
        &self.instructions
    }

    fn user_invocable(&self) -> bool {
        self.user_invocable
    }

    fn allows(&self, attempt: &Attempt) -> bool {
        allowed::allows(&self.allowed, attempt)
    }
}

impl Agent for OwnAgent {
    fn name(&self) -> &str {
        &self.name
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn instructions(&self) -> &str {
        &self.instructions
    }

    fn tools(&self) -> Option<Vec<&str>> {
        let tools = self.tools.as_ref()?;
        Some(tools.iter().map(String::as_str).collect())
    }

    fn read_only(&self) -> bool {
        self.read_only
    }

    fn tier(&self) -> Option<&str> {
        self.tier.as_deref()
    }

    fn effort(&self) -> Option<&str> {
        self.effort.as_deref()
    }

    fn model(&self) -> Option<&str> {
        self.model.as_deref()
    }

    fn skills(&self) -> Option<Vec<&str>> {
        Some(self.skills.as_ref()?.iter().map(String::as_str).collect())
    }

    fn subagents(&self) -> Option<Vec<&str>> {
        Some(
            self.subagents
                .as_ref()?
                .iter()
                .map(String::as_str)
                .collect(),
        )
    }
}

pub fn skill(document: Document, folder: &str, more: Option<&str>) -> Result<OwnSkill, String> {
    let name = document.text("name").unwrap_or(folder);
    if name != folder {
        return Err(format!(
            "its name `{name}` differs from its folder `{folder}`; rename one so they match"
        ));
    }
    if !skill_name(name) {
        return Err(format!(
            "its name `{name}` must be 1 to {LONGEST_NAME} lowercase letters, digits or single `-` between them"
        ));
    }
    let name = name.to_string();
    let description = described(&document)?;
    let user_invocable = !matches!(document.text("user-invocable"), Some("false" | "no"));
    let allowed = allowed::parse(document.text("allowed-tools").unwrap_or_default())?;
    let mut instructions = document.body;
    if let Some(place) = more {
        instructions.push_str(&format!(
            "\n\nThis skill's folder is {place}: a relative path in it starts there, and its other files are there; read them when its steps name them."
        ));
    }
    Ok(OwnSkill {
        name,
        description,
        instructions,
        user_invocable,
        allowed,
    })
}

pub fn agent(document: Document, stem: &str) -> Result<OwnAgent, String> {
    let name = document.text("name").unwrap_or(stem).to_string();
    if !agent_name(&name) {
        return Err(format!(
            "its name `{name}` must be 1 to {LONGEST_NAME} lowercase letters, digits, `-` or `_`"
        ));
    }
    let description = described(&document)?;
    Ok(OwnAgent {
        name,
        description,
        tools: document.list("tools").map(|listed| {
            listed
                .iter()
                .map(|name| sdk::renamed(name).to_string())
                .collect()
        }),
        tier: document.text("tier").map(str::to_string),
        effort: document.text("effort").map(str::to_string),
        read_only: document.flag("read_only"),
        model: document.text("model").map(str::to_string),
        skills: document.list("skills"),
        subagents: document.list("subagents"),
        instructions: document.body,
    })
}

fn skill_name(name: &str) -> bool {
    let part = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|each| each.is_ascii_lowercase() || each.is_ascii_digit())
    };
    name.len() <= LONGEST_NAME && name.split('-').all(part)
}

fn agent_name(name: &str) -> bool {
    let allowed =
        |each: char| each.is_ascii_lowercase() || each.is_ascii_digit() || "_-".contains(each);
    !name.is_empty() && name.len() <= LONGEST_NAME && name.chars().all(allowed)
}

fn described(document: &Document) -> Result<String, String> {
    let description = document.text("description").unwrap_or_default();
    if description.is_empty() || description.len() > LONGEST_DESCRIPTION {
        return Err(format!(
            "it needs a `description:` of 1 to {LONGEST_DESCRIPTION} characters saying when to use it"
        ));
    }
    if document.body.is_empty() {
        return Err("it has no instructions after the closing `---` line".to_string());
    }
    Ok(description.to_string())
}

pub fn skill_file(skill: &dyn Skill) -> String {
    let mut fields = vec![
        ("name", skill.name().to_string()),
        ("description", skill.description().to_string()),
    ];
    if !skill.user_invocable() {
        fields.push(("user-invocable", "false".to_string()));
    }
    write(&fields, skill.instructions())
}

pub fn agent_file(agent: &dyn Agent) -> String {
    let mut fields = vec![
        ("name", agent.name().to_string()),
        ("description", agent.description().to_string()),
    ];
    if let Some(tools) = agent.tools() {
        fields.push(("tools", tools.join(", ")));
    }
    if let Some(tier) = agent.tier() {
        fields.push(("tier", tier.to_string()));
    }
    if let Some(effort) = agent.effort() {
        fields.push(("effort", effort.to_string()));
    }
    if agent.read_only() {
        fields.push(("read_only", "true".to_string()));
    }
    if let Some(model) = agent.model() {
        fields.push(("model", model.to_string()));
    }
    for (key, listed) in [("skills", agent.skills()), ("subagents", agent.subagents())] {
        fields.extend(listed.map(|names| (key, names.join(", "))));
    }
    write(&fields, agent.instructions())
}

#[cfg(test)]
mod tests;
