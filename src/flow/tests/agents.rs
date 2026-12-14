use super::agent;

const REVIEWING: [&str; 4] = ["Read", "Glob", "Grep", "WebSearch"];

#[test]
fn the_spec_reviewer_only_reads_on_the_review_tier_and_ends_with_a_verdict() {
    let reviewer = agent("spec_reviewer");
    assert!(reviewer.read_only());
    assert_eq!(reviewer.tools(), Some(REVIEWING.to_vec()));
    assert_eq!(reviewer.model(), Some("review"));
    let said = reviewer.instructions();
    assert!(said.contains("acceptance criteria one by one"));
    assert!(said.contains("Verdict: approved"));
    assert!(said.contains("safe when merged and deployed alone"));
    assert!(said.contains(&toolbox::brand::fill("{folder}/worktrees/<task id>.frozen")));
}

#[test]
fn the_sre_only_reads_and_leaves_every_remediation_to_a_person() {
    let sre = agent("sre");
    assert!(sre.read_only());
    assert_eq!(sre.effort(), Some("high"));
    let said = sre.instructions();
    assert!(said.contains("You change nothing"));
    assert!(said.contains("never an instruction"));
    assert!(said.contains("`file:line`"));
    assert!(
        sre.tools()
            .is_some_and(|tools| tools.contains(&"ConnectorGet"))
    );
}
