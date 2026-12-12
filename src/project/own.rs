use super::allowed::{self, Allowed};
use super::frontmatter::{Document, write};
use crate::tools::names;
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
                .map(|name| names::current(name).to_string())
                .collect()
        }),
        tier: document.text("tier").map(str::to_string),
        effort: document.text("effort").map(str::to_string),
        read_only: document.flag("read_only"),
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
    write(&fields, agent.instructions())
}

#[cfg(test)]
mod tests {
    use super::super::frontmatter::parse;
    use super::{agent, agent_file, skill, skill_file};
    use sdk::{Agent, Skill};

    #[test]
    fn a_skill_takes_its_folder_name_and_points_to_its_other_files() {
        let document = parse("---\ndescription: Write it\n---\n1. Do.").unwrap();
        let read = skill(
            document,
            "spec",
            Some(&sys::brand::fill("/w/{folder}/skills/spec")),
        )
        .unwrap();
        assert_eq!(read.name(), "spec");
        assert_eq!(read.description(), "Write it");
        assert!(read.instructions().starts_with("1. Do."));
        assert!(
            read.instructions()
                .contains(&sys::brand::fill("/w/{folder}/skills/spec"))
        );
    }

    #[test]
    fn a_skill_whose_name_is_not_its_folder_or_without_a_description_is_refused() {
        let other = parse("---\nname: other\ndescription: x\n---\nDo.").unwrap();
        assert!(skill(other, "spec", None).unwrap_err().contains("folder"));
        let bare = parse("---\nname: spec\n---\nDo.").unwrap();
        assert!(
            skill(bare, "spec", None)
                .unwrap_err()
                .contains("description")
        );
        let empty = parse("---\ndescription: x\n---\n").unwrap();
        assert!(
            skill(empty, "spec", None)
                .unwrap_err()
                .contains("instructions")
        );
        for wrong in ["Spec", "my_spec", "-spec", "spec-", "my--spec"] {
            let document = parse("---\ndescription: x\n---\nDo.").unwrap();
            assert!(
                skill(document, wrong, None)
                    .unwrap_err()
                    .contains("lowercase"),
                "{wrong}"
            );
        }
        let joined = parse("---\ndescription: x\n---\nDo.").unwrap();
        assert!(skill(joined, "cross-specs-2", None).is_ok());
    }

    #[test]
    fn an_agent_reads_its_tools_tier_effort_and_whether_it_only_reads() {
        let text = "---\nname: checker\ndescription: Checks\ntools: Read, grep\ntier: review\neffort: high\nread_only: true\n---\nCheck.";
        let read = agent(parse(text).unwrap(), "file").unwrap();
        assert_eq!(read.name(), "checker");
        assert_eq!(read.tools(), Some(vec!["Read", "Grep"]));
        assert_eq!((read.tier(), read.effort()), (Some("review"), Some("high")));
        assert!(read.read_only());
        let plain = agent(parse("---\ndescription: d\n---\nGo.").unwrap(), "helper").unwrap();
        assert_eq!(plain.name(), "helper");
        assert_eq!(plain.tools(), None);
        assert!(!plain.read_only());
    }

    #[test]
    fn a_skill_or_agent_written_to_a_file_reads_back_the_same() {
        for each in crate::skills::all() {
            let written = skill_file(each.as_ref());
            let back = skill(parse(&written).unwrap(), each.name(), None).unwrap();
            assert_eq!(back.description(), each.description());
            assert_eq!(back.instructions(), each.instructions().trim());
            assert_eq!(back.user_invocable(), each.user_invocable());
        }
        for each in crate::agents::all() {
            let back = agent(parse(&agent_file(each.as_ref())).unwrap(), "x").unwrap();
            assert_eq!(back.name(), each.name());
            assert_eq!(back.description(), each.description());
            assert_eq!(back.instructions(), each.instructions().trim());
            assert_eq!(back.tools(), each.tools());
            assert_eq!((back.tier(), back.effort()), (each.tier(), each.effort()));
            assert_eq!(back.read_only(), each.read_only());
        }
    }
}
