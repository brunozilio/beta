use super::*;

#[test]
fn is_read_only_and_ends_with_the_critical_files() {
    assert!(Plan.read_only());
    assert_eq!(Plan.effort(), Some("high"));
    assert_eq!(Plan.tools(), Some(TOOLS.to_vec()));
    assert!(Plan.instructions().contains("reuse"));
    assert!(Plan.instructions().ends_with("one path per line."));
}
