use super::{checks_of, passed_of};
use crate::testing::parsed;

#[test]
fn one_failing_check_makes_the_pull_request_fail() {
    let of = |text: &str| checks_of(parsed(text).as_array().unwrap());
    assert_eq!(
        of(r#"[{"conclusion":"SUCCESS"},{"conclusion":"FAILURE"}]"#),
        "failing"
    );
    assert_eq!(
        of(r#"[{"conclusion":"SUCCESS"},{"status":"IN_PROGRESS"}]"#),
        "pending"
    );
    assert_eq!(of(r#"[{"conclusion":"SUCCESS"}]"#), "passing");
    assert_eq!(of("[]"), "");
}

#[test]
fn the_checks_that_passed_are_counted_out_of_all_of_them() {
    let of = |text: &str| passed_of(parsed(text).as_array().unwrap());
    let mixed = r#"[{"conclusion":"SUCCESS"},{"conclusion":"SKIPPED"},{"conclusion":"FAILURE"},{"status":"IN_PROGRESS"},{}]"#;
    assert_eq!(of(mixed), (2, 5));
    assert_eq!(
        of(r#"[{"state":"SUCCESS"},{"conclusion":"NEUTRAL"}]"#),
        (2, 2)
    );
    assert_eq!(of("[]"), (0, 0));
}
