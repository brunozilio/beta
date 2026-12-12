use super::*;

#[test]
fn never_merges_the_pull_request() {
    assert_eq!(Deliver.name(), "deliver");
    assert!(
        Deliver
            .instructions()
            .contains("Never merge, never approve")
    );
    let said = Deliver.instructions();
    assert!(said.contains("at most twice for the same failing step"));
    assert!(said.contains("monitor tool until it is merged or closed"));
    assert!(said.contains("in the merge order of the spec"));
    assert!(said.contains("specs/archive/<date>-<task id>/"));
    assert!(said.contains("the mutation score of the changed lines"));
    assert!(said.find("gh pr ready") < said.find("It merges last"));
}
