use super::checks_of;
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
