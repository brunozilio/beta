use super::{AGENTS, SKILLS};
use builtin::project::{Found, found};
use plugin::written;
use sdk::ports::Files;
use sdk::{Agent, Skill};
use std::fs;
use std::path::Path;
use toolbox::brand::fill;

mod agents;
mod init;
mod skills;

const BRANDS: [&str; 12] = [
    "claude",
    "anthropic",
    "openai",
    "chatgpt",
    "gpt-",
    "gemini",
    "copilot",
    "codex",
    "grok",
    "adapted from",
    "copyright",
    "mit license",
];

const ELSEWHERE: [&str; 13] = [
    "ConnectorGet",
    "ConnectorPost",
    "ConnectorCall",
    "ConnectorAttach",
    "LSP",
    "WebFetch",
    "WebSearch",
    "Skill",
    "Agent",
    "Monitor",
    "CronCreate",
    "CronDelete",
    "CronList",
];

fn read() -> Found {
    let files = testkit::Memory::default();
    let folder = toolbox::brand::folder();
    for each in written::all(SKILLS, fill) {
        let path = format!("/w/{folder}/skills/{}/SKILL.md", each.name);
        files.write(&path, &each.document).unwrap();
    }
    for each in written::all(AGENTS, fill) {
        let path = format!("/w/{folder}/agents/{}.md", each.name);
        files.write(&path, &each.document).unwrap();
    }
    found(&files, "/w")
}

fn skill(name: &str) -> Box<dyn Skill> {
    let found = read();
    let at = found.skills.into_iter().find(|each| each.name() == name);
    at.unwrap()
}

fn agent(name: &str) -> Box<dyn Agent> {
    let found = read();
    let at = found.agents.into_iter().find(|each| each.name() == name);
    at.unwrap()
}

fn said(name: &str) -> String {
    skill(name).instructions().to_string()
}

fn entries(folder: &str) -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(folder);
    let mut names: Vec<String> = fs::read_dir(path)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn sorted(listed: &[(&str, &str)], suffix: &str) -> Vec<String> {
    let mut names: Vec<String> = listed
        .iter()
        .map(|(name, _)| format!("{name}{suffix}"))
        .collect();
    names.sort();
    names
}

#[test]
fn every_document_in_the_folders_is_offered_and_nothing_else() {
    assert_eq!(entries("skills"), sorted(SKILLS, ""));
    assert_eq!(entries("agents"), sorted(AGENTS, ".md"));
}

#[test]
fn the_program_reads_every_skill_and_agent_the_plugin_offers() {
    let found = read();
    assert!(found.problems.is_empty(), "{:#?}", found.problems);
    assert_eq!(found.skills.len(), SKILLS.len());
    assert_eq!(found.agents.len(), AGENTS.len());
    for each in &found.skills {
        assert!(!each.description().is_empty() && !each.instructions().is_empty());
    }
}

#[test]
fn prompts_name_no_author_or_brand() {
    for (name, document) in SKILLS.iter().chain(AGENTS) {
        let lower = document.to_lowercase();
        let named: Vec<&str> = BRANDS
            .into_iter()
            .filter(|brand| lower.contains(brand))
            .collect();
        assert!(named.is_empty(), "{name} names {named:?}");
    }
}

#[test]
fn every_tool_an_agent_names_is_one_the_program_has() {
    let lent = crate::offer().unwrap().tools;
    let registered: Vec<String> = builtin::tools::all()
        .iter()
        .map(|tool| tool.name().to_string())
        .chain(lent.iter().map(|tool| tool.name().to_string()))
        .collect();
    for agent in read().agents {
        for name in agent.tools().unwrap_or_default() {
            assert!(
                registered.iter().any(|each| each == name) || ELSEWHERE.contains(&name),
                "{} lists {name}",
                agent.name()
            );
        }
    }
}

#[test]
fn the_review_skill_names_only_agents_the_plugin_or_the_program_offers() {
    let review = said("review");
    let program = builtin::agents::all();
    for name in ["spec_reviewer", "quality_reviewer", "security_reviewer"] {
        assert!(review.contains(name), "{name}");
        let offered = AGENTS.iter().any(|(agent, _)| *agent == name);
        let built = program.iter().any(|agent| agent.name() == name);
        assert!(offered || built, "{name}");
    }
}

#[test]
fn the_task_skill_names_only_skills_that_exist_in_the_order_of_the_flow() {
    let flow = said("task");
    let mut last = 0;
    for name in [
        "story",
        "spec",
        "scenarios",
        "automate",
        "implement",
        "review",
        "deliver",
    ] {
        let at = flow.find(&format!("{name}:")).unwrap_or(0);
        assert!(
            SKILLS.iter().any(|(skill, _)| *skill == name) && at > last,
            "{name}"
        );
        last = at;
    }
}
