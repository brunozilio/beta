use super::*;

#[test]
fn has_every_tool_and_may_change_things() {
    assert_eq!(GeneralPurpose.tools(), None);
    assert!(!GeneralPurpose.read_only());
}
