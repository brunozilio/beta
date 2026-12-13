use super::*;

#[test]
fn searches_with_bash_kept_to_reading_and_ends_with_the_critical_files() {
    assert!(!Plan.read_only());
    assert!(Plan.instructions().contains("only for commands that read"));
    assert_eq!(Plan.effort(), Some("high"));
    assert_eq!(Plan.tools(), Some(crate::agents::searching::TOOLS.to_vec()));
    assert!(Plan.instructions().contains("reuse"));
    assert!(Plan.instructions().ends_with("one path per line."));
}
