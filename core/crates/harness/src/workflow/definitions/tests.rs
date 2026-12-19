use crate::workflow::Definitions;
use testkit::workflow::workflow;

#[test]
fn a_definition_registered_again_unchanged_is_accepted_and_a_changed_one_is_refused() {
    let mut definitions = Definitions::new();
    let line = workflow("line").step("a").build();
    definitions.register(vec![line.clone()]).unwrap();
    definitions.register(vec![line]).unwrap();
    assert_eq!(definitions.all().len(), 1);
    let changed = workflow("line").step("b").build();
    let error = definitions.register(vec![changed]).unwrap_err();
    assert!(error.contains("raise the version"), "{error}");
}

#[test]
fn registration_is_checked_and_may_lean_on_what_is_already_registered() {
    let mut definitions = Definitions::new();
    let parent = workflow("parent").sub("kid", "child", 1).build();
    let error = definitions.register(vec![parent.clone()]).unwrap_err();
    assert!(error.contains("register it too"), "{error}");
    assert!(definitions.all().is_empty());
    definitions
        .register(vec![workflow("child").step("c").build()])
        .unwrap();
    definitions.register(vec![parent]).unwrap();
    let broken = workflow("broken").start("nowhere").step("a").build();
    assert!(definitions.register(vec![broken]).is_err());
}

#[test]
fn a_workflow_is_found_by_version_or_by_its_latest() {
    let mut definitions = Definitions::new();
    let one = workflow("line").step("a").build();
    let two = workflow("line").version(2).step("a").build();
    definitions.register(vec![two, one]).unwrap();
    assert_eq!(definitions.get("line", 1).unwrap().version, 1);
    assert_eq!(definitions.latest("line").unwrap().version, 2);
    assert!(definitions.get("line", 3).is_none());
    assert!(definitions.latest("other").is_none());
}
