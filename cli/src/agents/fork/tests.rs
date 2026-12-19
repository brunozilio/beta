use super::*;

#[test]
fn inherits_the_conversation_and_may_change_things() {
    assert!(Fork.fork());
    assert!(!Fork.read_only());
    assert!(Fork.instructions().contains("report once and stop"));
}
