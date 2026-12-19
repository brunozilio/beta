use super::all;
use crate::tools;

#[test]
fn every_agent_has_a_unique_name_and_a_prompt() {
    let agents = all();
    let mut names: Vec<&str> = agents.iter().map(|agent| agent.name()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), agents.len());
    assert!(
        agents
            .iter()
            .all(|a| !a.instructions().is_empty() && !a.description().is_empty())
    );
}

#[test]
fn the_main_agent_comes_first_and_the_program_brings_only_the_agents_any_team_uses() {
    let agents = all();
    let names: Vec<&str> = agents.iter().map(|agent| agent.name()).collect();
    assert_eq!(names, ["main", "explore", "general_purpose", "fork"]);
}

#[test]
fn every_listed_tool_is_a_registered_tool() {
    let registered: Vec<&str> = tools::with_configured()
        .iter()
        .map(|tool| tool.name())
        .collect();
    let engine = ["Skill", "WebFetch", "WebSearch"];
    for agent in all() {
        for name in agent.tools().unwrap_or_default() {
            assert!(
                registered.contains(&name) || engine.contains(&name),
                "{} lists {name}",
                agent.name()
            );
        }
    }
}
