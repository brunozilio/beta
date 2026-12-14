use super::all;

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

#[test]
fn prompts_name_no_author_or_brand() {
    let skills = all();
    let agents = crate::agents::all();
    let texts = skills
        .iter()
        .map(|skill| (skill.name(), skill.instructions()))
        .chain(
            agents
                .iter()
                .map(|agent| (agent.name(), agent.instructions())),
        );
    for (name, text) in texts {
        let lower = text.to_lowercase();
        let named: Vec<&str> = BRANDS
            .into_iter()
            .filter(|brand| lower.contains(brand))
            .collect();
        assert!(named.is_empty(), "{name} names {named:?}");
    }
}

#[test]
fn every_skill_has_a_unique_name_and_instructions() {
    let skills = all();
    let mut names: Vec<&str> = skills.iter().map(|skill| skill.name()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), skills.len());
    assert!(
        skills
            .iter()
            .all(|s| !s.instructions().is_empty() && !s.description().is_empty())
    );
}
