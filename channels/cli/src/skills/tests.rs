use super::all;
use sdk::Skill;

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
fn the_review_skill_names_only_agents_that_exist() {
    let agents = crate::agents::all();
    let review = super::review::Review.instructions();
    for name in ["spec_reviewer", "quality_reviewer", "security_reviewer"] {
        assert!(review.contains(name), "{name}");
        assert!(agents.iter().any(|agent| agent.name() == name), "{name}");
    }
}

#[test]
fn the_task_skill_names_only_skills_that_exist_in_the_order_of_the_flow() {
    let flow = super::task::Task.instructions();
    let skills = all();
    let names: Vec<&str> = skills.iter().map(|skill| skill.name()).collect();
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
        assert!(names.contains(&name) && at > last, "{name}");
        last = at;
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
