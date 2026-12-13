use super::*;
use testkit::decide;

#[test]
fn everything_is_allowed() {
    assert_eq!(decide(&Bypass, true, false), Decision::Allow);
    assert_eq!(decide(&Bypass, false, true), Decision::Allow);
    assert_eq!(decide(&Bypass, false, false), Decision::Allow);
}

#[test]
fn has_its_footer() {
    assert_eq!(Bypass.footer(), "⏵⏵ bypass permissions on");
}
