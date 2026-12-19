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
    assert!(brought.skills.iter().all(|each| each.plugin == NAME));
    let tools: Vec<&str> = brought.tools.iter().map(|each| each.name()).collect();
    assert!(tools.contains(&"ServiceMap") && tools.contains(&"Present"));
    assert!(brought.hooks.iter().any(|each| each.name() == "frozen"));
    assert!(brought.roles.iter().any(|role| role.name == "review"));
    assert!(
        loaded
            .signers
            .iter()
            .any(|each| each.scheme() == "veracode")
    );
}
