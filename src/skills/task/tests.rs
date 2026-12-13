use super::*;

#[test]
fn stops_at_each_human_gate() {
    assert_eq!(Task.name(), "task");
    assert!(Task.instructions().contains("Stop at every gate"));
}
