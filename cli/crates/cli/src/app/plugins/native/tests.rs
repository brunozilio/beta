use super::{NAME, built_in};
use crate::app::plugins::Loaded;

#[test]
fn the_development_workflow_is_built_into_the_program_and_named_as_no_plugin() {
    let mut loaded = Loaded::empty(Vec::new());
    built_in(&mut loaded);
    assert_eq!(loaded.problems, Vec::<String>::new());
    assert!(loaded.plugged.is_empty());
    let brought = &loaded.brought;
    assert!(brought.skills.iter().any(|each| each.name == "task"));
    assert!(brought.agents.iter().any(|each| each.name == "sre"));
    assert!(
        brought
            .skills
            .iter()
            .all(|each| [NAME, "agency"].contains(&each.plugin.as_str()))
    );
    let tools: Vec<&str> = brought.tools.iter().map(|each| each.name()).collect();
    assert!(tools.contains(&"ServiceMap") && tools.contains(&"Present"));
    assert!(tools.contains(&"ReviewMap"));
    assert!(brought.hooks.iter().any(|each| each.name() == "frozen"));
    assert!(brought.hooks.iter().any(|each| each.name() == "evidence"));
    assert!(brought.roles.iter().any(|role| role.name == "review"));
    assert!(
        loaded
            .signers
            .iter()
            .any(|each| each.scheme() == "veracode")
    );
}

#[test]
fn every_provider_and_the_agency_come_with_the_program_and_need_no_install() {
    let mut loaded = Loaded::empty(Vec::new());
    built_in(&mut loaded);
    let ids: Vec<&str> = loaded.providers.iter().map(|each| each.info().id).collect();
    assert_eq!(ids.len(), 8);
    assert!(ids.contains(&"claude") && ids.contains(&"compatible") && ids.contains(&"local"));
    assert!(loaded.sign_ins.iter().any(|each| each.id() == "claude"));
    assert!(!loaded.brought.tiers.is_empty());
    assert!(
        loaded
            .brought
            .skills
            .iter()
            .any(|each| each.name == "agency")
    );
    assert!(super::within("provider-claude") && !super::within("remote-control"));
}
