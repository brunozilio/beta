use crate::ai_providers::wires::Wire;
use crate::ai_providers::wires::responses::classify;
use crate::ai_providers::wires::testing::{datas, run};
use sdk::{Kind, Refusal};

#[test]
fn failures_say_what_kind_of_failure_it_was() {
    let failed = |code: &str| {
        let event = format!(
            r#"{{"type":"response.failed","response":{{"error":{{"code":"{code}","message":"m"}}}}}}"#
        );
        run(Wire::Responses, &datas(&[&event]))
            .error
            .map(|e| e.kind)
    };
    assert_eq!(failed("rate_limit_exceeded"), Some(Kind::Overloaded));
    assert_eq!(failed("context_length_exceeded"), Some(Kind::TooLong));
    assert_eq!(failed("invalid_api_key"), Some(Kind::Unauthorized));
    assert_eq!(failed("other"), Some(Kind::Provider));
    let empty = run(
        Wire::Responses,
        &datas(&[r#"{"type":"response.completed","response":{"status":"completed"}}"#]),
    );
    assert_eq!(
        empty.error,
        Some(Refusal::new(Kind::Provider, "empty_response"))
    );
}

#[test]
fn refusals_say_what_kind_they_are() {
    assert_eq!(
        classify(401, r#"{"detail":"Unauthorized"}"#).kind,
        Kind::Unauthorized
    );
    let limit =
        r#"{"error":{"type":"usage_limit_reached","message":"The usage limit has been reached"}}"#;
    assert_eq!(
        classify(429, limit),
        Refusal::new(Kind::Overloaded, "The usage limit has been reached")
    );
    assert_eq!(
        classify(500, r#"{"error":{"message":"boom"}}"#),
        Refusal::new(Kind::Overloaded, "boom")
    );
    assert_eq!(
        classify(400, "nope"),
        Refusal::new(Kind::Provider, "HTTP 400: nope")
    );
    let failed = r#"{"type":"response.failed","response":{"error":{"code":"context_length_exceeded","message":"too long"}}}"#;
    assert_eq!(
        run(Wire::Responses, &datas(&[failed])).error,
        Some(Refusal::new(Kind::TooLong, "too long"))
    );
}
