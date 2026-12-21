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

#[test]
fn the_checks_that_passed_are_counted_apart() {
    let rollup =
        parsed(r#"[{"conclusion":"SUCCESS"},{"conclusion":"SKIPPED"},{"status":"IN_PROGRESS"}]"#);
    assert_eq!(super::passed_of(rollup.as_array().unwrap()), 2);
}

#[test]
fn a_review_keeps_only_who_wrote_it_and_its_verdict() {
    let found = parsed(
        r#"[{"author":{"login":"marina"},"state":"APPROVED","body":"ship it"},{"author":null,"state":"COMMENTED"}]"#,
    );
    let reviews = super::reviews_of(found.as_array().unwrap());
    assert_eq!(reviews, parsed(r#"[{"by":"marina","state":"APPROVED"}]"#));
}
