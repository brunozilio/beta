use super::*;

#[test]
fn asks_the_qa_before_any_code_is_written() {
    assert_eq!(Scenarios.name(), "scenarios");
    assert!(
        Scenarios
            .instructions()
            .contains("No code is written before this approval")
    );
    assert!(
        Scenarios
            .instructions()
            .contains("the spec's approval never covers the scenarios")
    );
}
