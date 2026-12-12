use super::*;
use testkit::decide;

#[test]
fn reads_and_edits_are_allowed_and_other_calls_ask() {
    assert_eq!(decide(&AcceptEdits, true, false), Decision::Allow);
    assert_eq!(decide(&AcceptEdits, false, true), Decision::Allow);
    assert_eq!(decide(&AcceptEdits, false, false), Decision::Ask);
}

#[test]
fn has_its_footer() {
    assert_eq!(AcceptEdits.footer(), "⏵⏵ accept edits on");
}
