use super::*;
use crate::modes::testing::decide;

#[test]
fn reads_and_edits_are_allowed_and_other_calls_ask() {
    assert_eq!(decide(judged, true, false), Decision::Allow);
    assert_eq!(decide(judged, false, true), Decision::Allow);
    assert_eq!(decide(judged, false, false), Decision::Ask);
}

#[test]
fn has_its_footer() {
    assert_eq!(AcceptEdits.footer(), "⏵⏵ accept edits on");
}
