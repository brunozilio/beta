mod frontmatter;
mod own;
pub mod settings;

use sdk::ports::Files;
use sdk::{Agent, Skill};

pub use own::{agent_file, skill_file};

pub const SKILLS: &str = ".beta/skills";
pub const AGENTS: &str = ".beta/agents";
pub const FLOW: [&str; 19] = [
    "story",
    "task",
    "spec",
    "scenarios",
    "automate",
    "implement",
    "mutation",
    "review",
    "deliver",
    "cross_specs",
    "release",
    "validate",
    "retro",
    "incident",
    "watch",
    "spec_reviewer",
    "quality_reviewer",
    "security_reviewer",
    "sre",
];
const LARGEST: usize = 256 * 1024;
const SKILL_FILE: &str = "SKILL.md";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Copied {
    pub written: Vec<String>,
    pub kept: Vec<String>,
    pub unknown: Vec<String>,
}

#[derive(Default)]
pub struct Found {
    pub skills: Vec<Box<dyn Skill>>,
    pub agents: Vec<Box<dyn Agent>>,
    pub problems: Vec<String>,
}

pub fn found(files: &dyn Files, root: &str) -> Found {
    let root = root.trim_end_matches('/');
    let mut found = Found::default();
    for folder in listed(files, &format!("{root}/{SKILLS}"), true) {
        let path = format!("{folder}/{SKILL_FILE}");
        let name = last(&folder);
        let more = files.list(&folder).map_or(0, |entries| entries.len()) > 1;
        let read = document(files, &path)
            .and_then(|document| own::skill(document, name, more.then_some(folder.as_str())));
        match read {
            Ok(skill) => found.skills.push(Box::new(skill)),
            Err(why) => found.problems.push(format!("skipped {path}: {why}")),
        }
    }
    for path in listed(files, &format!("{root}/{AGENTS}"), false) {
        let Some(stem) = last(&path).strip_suffix(".md") else {
            continue;
        };
        match document(files, &path).and_then(|document| own::agent(document, stem)) {
            Ok(agent) => found.agents.push(Box::new(agent)),
            Err(why) => found.problems.push(format!("skipped {path}: {why}")),
        }
    }
    found
}

pub fn copy(files: &dyn Files, root: &str, names: &[&str]) -> Result<Copied, String> {
    let root = root.trim_end_matches('/');
    let (skills, agents) = (crate::skills::all(), crate::agents::all());
    let mut copied = Copied::default();
    for name in names {
        let skill = skills.iter().find(|each| each.name() == *name);
        let agent = agents.iter().find(|each| each.name() == *name);
        let file = match (skill, agent) {
            (Some(skill), _) => (
                format!("{SKILLS}/{name}/{SKILL_FILE}"),
                skill_file(skill.as_ref()),
            ),
            (None, Some(agent)) => (format!("{AGENTS}/{name}.md"), agent_file(agent.as_ref())),
            (None, None) => {
                copied.unknown.push(name.to_string());
                continue;
            }
        };
        let (path, text) = file;
        let full = format!("{root}/{path}");
        if files.exists(&full) {
            copied.kept.push(path);
            continue;
        }
        files.write(&full, &text)?;
        copied.written.push(path);
    }
    Ok(copied)
}

pub fn gathered(files: &dyn Files, folders: &[String]) -> Found {
    let mut all = Found::default();
    for folder in folders.iter().rev() {
        let one = found(files, folder);
        all.skills = replaced(std::mem::take(&mut all.skills), one.skills, |a, b| {
            a.name() == b.name()
        });
        all.agents = replaced(std::mem::take(&mut all.agents), one.agents, |a, b| {
            a.name() == b.name()
        });
        all.problems.extend(one.problems);
    }
    all
}

pub fn skills(built: Vec<Box<dyn Skill>>, own: Vec<Box<dyn Skill>>) -> Vec<Box<dyn Skill>> {
    replaced(built, own, |one, other| one.name() == other.name())
}

pub fn agents(built: Vec<Box<dyn Agent>>, own: Vec<Box<dyn Agent>>) -> Vec<Box<dyn Agent>> {
    replaced(built, own, |one, other| one.name() == other.name())
}

fn replaced<T: ?Sized>(
    mut built: Vec<Box<T>>,
    own: Vec<Box<T>>,
    same: impl Fn(&T, &T) -> bool,
) -> Vec<Box<T>> {
    for each in own {
        match built.iter().position(|old| same(old, &each)) {
            Some(at) => built[at] = each,
            None => built.push(each),
        }
    }
    built
}

fn listed(files: &dyn Files, folder: &str, folders: bool) -> Vec<String> {
    let entries = files.list(folder).unwrap_or_default();
    let mut paths: Vec<String> = entries
        .into_iter()
        .filter(|entry| entry.folder == folders)
        .map(|entry| entry.path)
        .collect();
    paths.sort();
    paths
}

fn last(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn document(files: &dyn Files, path: &str) -> Result<frontmatter::Document, String> {
    let text = files.read(path)?;
    if text.len() > LARGEST {
        return Err(format!("it is larger than {} KB", LARGEST / 1024));
    }
    frontmatter::parse(&text)
}

#[cfg(test)]
mod tests {
    use super::{FLOW, agents, copy, found, skills};
    use sdk::ports::Files;
    use testkit::Memory;

    fn disk(entries: &[(&str, &str)]) -> Memory {
        let files = Memory::default();
        for (path, text) in entries {
            files.write(path, text).unwrap();
        }
        files
    }

    #[test]
    fn the_skills_and_agents_of_the_workspace_are_read_and_the_broken_ones_named() {
        let files = disk(&[
            (
                "/w/.beta/skills/spec/SKILL.md",
                "---\ndescription: Ours\n---\nOur spec.",
            ),
            ("/w/.beta/skills/spec/template.md", "# Spec"),
            (
                "/w/.beta/skills/notes/SKILL.md",
                "---\ndescription: Notes\n---\nNote.",
            ),
            ("/w/.beta/skills/broken/SKILL.md", "no fences"),
            (
                "/w/.beta/agents/checker.md",
                "---\ndescription: Checks\n---\nCheck.",
            ),
            ("/w/.beta/agents/readme.txt", "not an agent"),
        ]);
        let found = found(&files, "/w/");
        let names: Vec<&str> = found.skills.iter().map(|each| each.name()).collect();
        assert_eq!(names, ["notes", "spec"]);
        assert!(
            found.skills[1]
                .instructions()
                .contains("/w/.beta/skills/spec")
        );
        assert!(
            !found.skills[0]
                .instructions()
                .contains("/w/.beta/skills/notes")
        );
        assert_eq!(found.agents.len(), 1);
        assert_eq!(found.problems.len(), 1);
        assert!(found.problems[0].starts_with("skipped /w/.beta/skills/broken/SKILL.md: "));
    }

    #[test]
    fn a_workspace_without_a_harness_folder_brings_nothing() {
        let found = found(&Memory::default(), "/w");
        assert!(found.skills.is_empty() && found.agents.is_empty() && found.problems.is_empty());
    }

    #[test]
    fn the_workspace_replaces_a_built_in_by_name_and_adds_the_rest() {
        let files = disk(&[
            (
                "/w/.beta/skills/spec/SKILL.md",
                "---\ndescription: Ours\n---\nOur spec.",
            ),
            (
                "/w/.beta/skills/notes/SKILL.md",
                "---\ndescription: Notes\n---\nNote.",
            ),
            (
                "/w/.beta/agents/main.md",
                "---\ndescription: Ours\n---\nLead.",
            ),
        ]);
        let found = found(&files, "/w");
        let built = crate::skills::all();
        let at = built.iter().position(|each| each.name() == "spec");
        let merged = skills(built, found.skills);
        let spec = merged.iter().position(|each| each.name() == "spec");
        assert_eq!(spec, at);
        assert_eq!(merged[spec.unwrap_or_default()].instructions(), "Our spec.");
        assert_eq!(merged.last().map(|each| each.name()), Some("notes"));
        let merged = agents(crate::agents::all(), found.agents);
        assert_eq!(merged[0].instructions(), "Lead.");
        assert_eq!(merged.len(), crate::agents::all().len());
    }

    #[test]
    fn copying_the_flow_writes_each_file_once_and_reads_back_as_the_built_in() {
        let files = disk(&[(
            "/w/.beta/skills/spec/SKILL.md",
            "---\ndescription: Ours\n---\nOur spec.",
        )]);
        let copied = copy(&files, "/w", &FLOW).unwrap();
        assert_eq!(copied.written.len(), FLOW.len() - 1);
        assert_eq!(copied.kept, [".beta/skills/spec/SKILL.md"]);
        assert!(
            copied
                .written
                .contains(&".beta/agents/spec_reviewer.md".to_string())
        );
        let again = copy(&files, "/w", &["task", "nothing"]).unwrap();
        assert_eq!(again.kept, [".beta/skills/task/SKILL.md"]);
        assert_eq!(again.unknown, ["nothing"]);
        let found = found(&files, "/w");
        assert!(found.problems.is_empty(), "{:?}", found.problems);
        assert_eq!(found.skills.len() + found.agents.len(), FLOW.len());
        let task = found.skills.iter().find(|each| each.name() == "task");
        let built = crate::skills::all();
        let original = built.iter().find(|each| each.name() == "task");
        assert_eq!(
            task.map(|each| each.instructions()),
            original.map(|each| each.instructions().trim())
        );
    }

    #[test]
    fn the_flow_names_only_built_in_skills_and_agents() {
        let skills = crate::skills::all();
        let agents = crate::agents::all();
        for name in FLOW {
            let known = skills.iter().any(|each| each.name() == name)
                || agents.iter().any(|each| each.name() == name);
            assert!(known, "{name}");
        }
    }
}
