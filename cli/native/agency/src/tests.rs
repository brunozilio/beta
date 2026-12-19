use super::{AGENTS, SKILLS, offer};
use builtin::project::{Brought, Offered, offered};
use std::fs;
use std::path::Path;

const FORBIDDEN: [&str; 29] = [
    "claude",
    "anthropic",
    "openai",
    "chatgpt",
    "gpt-",
    "gemini",
    "copilot",
    "grok",
    "facebook",
    "instagram",
    "meta ads",
    "google",
    "tiktok",
    "youtube",
    "reddit",
    "linkedin",
    "whatsapp",
    "figma",
    "asana",
    "blender",
    "davinci",
    "remotion",
    "whisper",
    "elevenlabs",
    "hotmart",
    "stripe",
    "adapted from",
    "copyright",
    "\u{2014}",
];

fn brought() -> Brought {
    let each = |(name, document): &(&str, &str)| Offered {
        plugin: "agency".to_string(),
        name: name.to_string(),
        document: document.to_string(),
    };
    Brought {
        skills: SKILLS.iter().map(each).collect(),
        agents: AGENTS.iter().map(each).collect(),
        ..Brought::default()
    }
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
fn the_program_takes_every_skill_and_agent_the_plugin_offers() {
    let found = offered(&brought());
    assert!(found.problems.is_empty(), "{:#?}", found.problems);
    assert_eq!(found.skills.len(), SKILLS.len());
    assert_eq!(found.agents.len(), AGENTS.len());
    assert_eq!(offer().unwrap().skills.len(), SKILLS.len());
}

#[test]
fn no_document_names_a_vendor_a_product_or_an_author() {
    for (name, document) in SKILLS.iter().chain(AGENTS) {
        let lower = document.to_lowercase();
        let named: Vec<&str> = FORBIDDEN
            .into_iter()
            .filter(|word| lower.contains(word))
            .collect();
        assert!(named.is_empty(), "{name} names {named:?}");
    }
}

#[test]
fn the_agency_manual_names_every_agent_and_every_skill_is_reached_from_another() {
    let manual = SKILLS[0].1;
    for (agent, _) in AGENTS {
        assert!(manual.contains(&format!("`{agent}`")), "{agent}");
    }
    for (skill, _) in &SKILLS[1..] {
        let quoted = format!("`{skill}`");
        let named = SKILLS
            .iter()
            .chain(AGENTS)
            .any(|(other, document)| other != skill && document.contains(&quoted));
        assert!(named, "nothing points to the skill {skill}");
    }
}

#[test]
fn every_tool_an_agent_names_is_one_the_program_has() {
    let spec = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/browser/spec/tools.json"),
    )
    .unwrap();
    let browser = json::parse(&spec).unwrap();
    let mut known: Vec<String> = builtin::tools::all()
        .iter()
        .map(|tool| tool.name().to_string())
        .collect();
    known.extend(
        [
            "ConnectorGet",
            "ConnectorPost",
            "ConnectorCall",
            "ConnectorAttach",
            "LSP",
            "REPL",
            "WebFetch",
            "WebSearch",
            "Skill",
            "Agent",
        ]
        .map(String::from),
    );
    let named = |value: &json::Value| {
        value
            .get("name")
            .and_then(json::Value::as_str)
            .map(String::from)
    };
    if let Some(tools) = browser.as_array() {
        known.extend(tools.iter().filter_map(named));
    }
    for agent in offered(&brought()).agents {
        for tool in agent.tools().unwrap_or_default() {
            assert!(
                known.iter().any(|each| each == tool),
                "{} names {tool}",
                agent.name()
            );
        }
    }
}
