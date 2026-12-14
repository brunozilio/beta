use super::*;
use crate::modes::testing::decide;

#[test]
fn everything_is_allowed() {
    assert_eq!(decide(judged, true, false), Decision::Allow);
    assert_eq!(decide(judged, false, true), Decision::Allow);
    assert_eq!(decide(judged, false, false), Decision::Allow);
}

#[test]
fn has_its_footer() {
    assert_eq!(Bypass.footer(), "⏵⏵ bypass permissions on");
}
