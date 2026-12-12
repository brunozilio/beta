use super::*;

#[test]
fn never_weakens_a_scenario_to_make_its_test_pass() {
    assert_eq!(Automate.name(), "automate");
    let said = Automate.instructions();
    assert!(said.contains("Never weaken a scenario"));
    assert!(said.contains("Each one must fail now"));
    assert!(said.find("Each one must fail now") < said.find(".frozen"));
    assert!(said.contains("Write no code of the change itself"));
    assert!(said.contains("beside its worktree and outside it, so it is never committed"));
}
