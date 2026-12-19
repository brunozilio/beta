use super::commanded;

#[test]
fn a_line_that_starts_with_a_slash_or_a_bang_is_a_command() {
    assert!(commanded("/model") && commanded(" !ls"));
    assert!(!commanded("fix /model") && !commanded(""));
}
