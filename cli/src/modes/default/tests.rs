use super::*;
use crate::modes::testing::decide;

#[test]
fn reads_are_allowed_and_everything_else_asks() {
    assert_eq!(decide(judged, true, false), Decision::Allow);
    assert_eq!(decide(judged, false, true), Decision::Ask);
    assert_eq!(decide(judged, false, false), Decision::Ask);
}

#[test]
fn shows_nothing_in_the_footer() {
    assert_eq!(Default.footer(), "");
}
