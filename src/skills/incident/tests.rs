use super::*;

#[test]
fn investigates_through_the_sre_agent_and_files_a_bug_only_after_approval() {
    assert_eq!(Incident.name(), "incident");
    let said = Incident.instructions();
    assert!(said.contains("You never fix, restart, roll back or run a runbook yourself"));
    assert!(said.find("When people are still affected") < said.find("the sre agent"));
    assert!(said.contains("Never take a cause on trust"));
    assert!(
        said.find("to the person on call for approval with ExitPlanMode")
            < said.find("create it in the tracker")
    );
    assert!(said.contains("regression test"));
}
