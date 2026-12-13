use super::*;

#[test]
fn tells_the_model_to_run_and_read_the_output() {
    assert_eq!(RunAndCheck.name(), "run-and-check");
    assert!(RunAndCheck.instructions().contains("Read the whole output"));
}

#[test]
fn drives_the_change_itself_probes_around_it_and_ends_with_a_verdict() {
    let said = RunAndCheck.instructions();
    assert!(said.contains("drive the change itself"));
    assert!(said.contains("at least one thing around the change"));
    assert!(
        ["PASS", "FAIL", "BLOCKED", "SKIP"]
            .iter()
            .all(|v| said.contains(v))
    );
}
