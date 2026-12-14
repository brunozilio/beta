use super::{Brought, Offered, layered};
use crate::project::Found;

fn offered(skills: &[Offered], agents: &[Offered]) -> Found {
    super::offered(&Brought {
        skills: skills.to_vec(),
        agents: agents.to_vec(),
        ..Brought::default()
    })
}

fn one(name: &str, body: &str) -> Offered {
    Offered {
        plugin: "agency".to_string(),
        name: name.to_string(),
        document: format!("---\nname: {name}\ndescription: Use it for {name}.\n---\n{body}"),
    }
}

#[test]
fn a_plugin_brings_skills_and_agents_in_the_order_offered() {
    let found = offered(
        &[one("brief-intake", "Ask."), one("weekly-plan", "Plan.")],
        &[one("campaign_manager", "Run.")],
    );
    let skills: Vec<&str> = found.skills.iter().map(|each| each.name()).collect();
    assert_eq!(skills, ["brief-intake", "weekly-plan"]);
    assert_eq!(found.agents[0].name(), "campaign_manager");
    assert_eq!(found.agents[0].instructions(), "Run.");
    assert!(found.problems.is_empty(), "{:?}", found.problems);
}

#[test]
fn a_name_already_built_in_is_left_out_and_named() {
    let found = offered(&[one("commit", "Mine.")], &[one("explore", "Mine.")]);
    assert!(found.skills.is_empty());
    assert!(found.agents.is_empty());
    assert_eq!(found.problems.len(), 2);
    assert!(
        found.problems[0].contains("skill named commit"),
        "{}",
        found.problems[0]
    );
}

#[test]
fn the_second_plugin_offering_a_name_is_left_out() {
    let mut other = one("brief-intake", "Theirs.");
    other.plugin = "other".to_string();
    let found = offered(&[one("brief-intake", "Ours."), other], &[]);
    assert_eq!(found.skills.len(), 1);
    assert_eq!(found.skills[0].instructions(), "Ours.");
    assert!(found.problems[0].contains("plugin other"));
}

#[test]
fn a_document_whose_name_differs_from_the_offer_is_refused() {
    let mut wrong = one("brief-intake", "Ask.");
    wrong.name = "intake".to_string();
    let mut agent = one("planner", "Plan.");
    agent.name = "other".to_string();
    let found = offered(&[wrong], &[agent]);
    assert!(found.skills.is_empty() && found.agents.is_empty());
    assert_eq!(found.problems.len(), 2);
}

#[test]
fn a_repository_or_personal_file_replaces_what_a_plugin_brings() {
    let plugged = offered(&[one("brief-intake", "Plugin.")], &[]);
    let own = offered(&[one("brief-intake", "Team.")], &[]);
    let found = layered(plugged, own);
    assert_eq!(found.skills.len(), 1);
    assert_eq!(found.skills[0].instructions(), "Team.");
    let empty = layered(Found::default(), Found::default());
    assert!(empty.skills.is_empty());
}
