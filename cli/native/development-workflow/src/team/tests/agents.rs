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

#[test]
fn the_plan_agent_reads_with_bash_kept_to_reading_and_ends_with_the_critical_files() {
    let plan = agent("plan");
    assert!(!plan.read_only());
    assert_eq!(plan.effort(), Some("high"));
    let said = plan.instructions();
    assert!(said.contains("only for commands that read"));
    assert!(said.contains("with ServiceMap"));
    assert!(said.contains("reuse"));
    assert!(said.ends_with("one path per line."));
    let tools = plan.tools().unwrap_or_default();
    for missing in ["Edit", "Write", "Agent", "ExitPlanMode", "Present"] {
        assert!(!tools.contains(&missing), "{missing}");
    }
}

#[test]
fn the_implementer_edits_in_its_folder_on_the_execute_model_and_reaches_no_other_agent() {
    let implementer = agent("implementer");
    assert!(!implementer.read_only());
    assert_eq!(implementer.model(), Some("execute"));
    assert_eq!(implementer.effort(), Some("medium"));
    let tools = implementer.tools().unwrap_or_default();
    for missing in ["Agent", "SendMessage", "AskUserQuestion"] {
        assert!(!tools.contains(&missing), "{missing}");
    }
    let said = implementer.instructions();
    assert!(said.contains("only in the folder the brief names"));
    assert!(said.contains("Run every test the brief names"));
    assert!(said.ends_with("Open problems: what is unfinished, failing or unverified, or `none`."));
}

#[test]
fn the_quality_and_security_reviewers_only_read_on_the_review_model_and_end_with_a_verdict() {
    for (name, mark) in [
        (
            "quality_reviewer",
            "a pattern the project already follows is not a finding",
        ),
        (
            "security_reviewer",
            "Report only what you are confident can be exploited",
        ),
    ] {
        let reviewer = agent(name);
        assert!(reviewer.read_only(), "{name}");
        assert_eq!(reviewer.tools(), Some(REVIEWING.to_vec()), "{name}");
        assert_eq!(reviewer.model(), Some(crate::REVIEW), "{name}");
        assert!(reviewer.instructions().contains(mark), "{name}");
        assert!(
            reviewer.instructions().contains("Verdict: approved"),
            "{name}"
        );
    }
    assert!(
        agent("quality_reviewer")
            .instructions()
            .contains("patches a symptom")
    );
    assert!(
        agent("quality_reviewer")
            .instructions()
            .contains("When the request asks for another answer format")
    );
}
