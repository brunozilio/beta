pub(crate) mod allowed;
mod frontmatter;
pub mod init;
mod offered;
mod own;
mod readme;
pub mod settings;
pub mod trust;

use sdk::ports::Files;
use sdk::{Agent, Skill};

pub use offered::{Brought, Offered, layered, offered};
pub use own::{agent_file, skill_file};
pub use readme::explain_worktrees;

pub const FLOW: [&str; 19] = [
    "discover",
    "story",
    "task",
    "spec",
    "scenarios",
    "automate",
    "implement",
    "mutation",
    "review",
    "deliver",
    "cross-specs",
    "release",
    "validate",
    "retro",
    "incident",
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

fn skills_folder() -> String {
    format!("{}/skills", toolbox::brand::folder())
}

fn agents_folder() -> String {
    format!("{}/agents", toolbox::brand::folder())
}

pub fn found(files: &dyn Files, root: &str) -> Found {
    let root = root.trim_end_matches('/');
    let mut found = Found::default();
    read_skills(files, root, &mut found);
    for path in listed(files, &format!("{root}/{}", agents_folder()), false) {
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

pub fn personal(files: &dyn Files, home: &str) -> Found {
    let mut found = Found::default();
    let home = home.trim_end_matches('/');
    if !home.is_empty() {
        read_skills(files, home, &mut found);
    }
    found
}

fn read_skills(files: &dyn Files, root: &str, found: &mut Found) {
    for folder in listed(files, &format!("{root}/{}", skills_folder()), true) {
        let path = format!("{folder}/{SKILL_FILE}");
        if !files.exists(&path) {
            continue;
        }
        let name = last(&folder);
        let more = files.list(&folder).map_or(0, |entries| entries.len()) > 1;
        let read = document(files, &path)
            .and_then(|document| own::skill(document, name, more.then_some(folder.as_str())));
        match read {
            Ok(skill) => found.skills.push(Box::new(skill)),
            Err(why) => found.problems.push(format!("skipped {path}: {why}")),
        }
    }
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
                format!("{}/{name}/{SKILL_FILE}", skills_folder()),
                skill_file(skill.as_ref()),
            ),
            (None, Some(agent)) => (
                format!("{}/{name}.md", agents_folder()),
                agent_file(agent.as_ref()),
            ),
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

pub fn gathered(files: &dyn Files, folders: &[String], home: &str) -> Found {
    let mut all = personal(files, home);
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
mod tests;
