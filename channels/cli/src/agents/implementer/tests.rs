use super::*;

#[test]
fn may_edit_and_run_commands_but_reaches_no_other_agent() {
    assert!(!Implementer.read_only());
    assert_eq!(Implementer.tools(), Some(TOOLS.to_vec()));
    for missing in ["Agent", "SendMessage", "AskUserQuestion"] {
        assert!(!TOOLS.contains(&missing), "{missing}");
    }
}

#[test]
fn runs_on_the_execute_model_at_medium_effort() {
    assert_eq!(Implementer.model(), Some("execute"));
    assert_eq!(Implementer.effort(), Some("medium"));
}

#[test]
fn stays_in_its_folder_runs_the_named_tests_and_ends_with_the_report_form() {
    assert!(INSTRUCTIONS.contains("only in the folder the brief names"));
    assert!(INSTRUCTIONS.contains("Run every test the brief names"));
    assert!(
        INSTRUCTIONS
            .ends_with("Open problems: what is unfinished, failing or unverified, or `none`.")
    );
}
