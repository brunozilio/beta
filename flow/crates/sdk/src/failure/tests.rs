use super::*;

#[test]
fn a_new_failure_may_be_retried_and_is_a_plain_error() {
    let failure = Failure::new("card declined");
    assert!(!failure.fatal);
    assert_eq!(failure.kind, ERROR);
    assert!(Failure::fatal("no such account").fatal);
    assert_eq!(Failure::of_kind("timeout", "slow").kind, "timeout");
}

#[test]
fn reads_back_what_it_writes() {
    let failure = Failure {
        message: "boom".to_string(),
        fatal: true,
        kind: "breaker".to_string(),
    };
    assert_eq!(Failure::from_json(&failure.to_json()).unwrap(), failure);
}

#[test]
fn reads_a_failure_that_gives_only_its_message() {
    let read = Failure::from_json(&json::parse(r#"{"message":""}"#).unwrap()).unwrap();
    assert_eq!(read, Failure::new(""));
}

#[test]
fn refuses_a_malformed_failure() {
    let wrong = [
        ("{}", "needs \"message\""),
        (r#"{"message":1}"#, "must be a string"),
        (r#"{"message":"m","fatal":"yes"}"#, "true or false"),
        (r#"{"message":"m","kind":""}"#, "empty"),
        (r#"{"message":"m","code":3}"#, "unknown field"),
        ("\"m\"", "JSON object"),
    ];
    for (text, expected) in wrong {
        let error = Failure::from_json(&json::parse(text).unwrap()).unwrap_err();
        assert!(error.contains(expected), "{text}: {error}");
    }
}
