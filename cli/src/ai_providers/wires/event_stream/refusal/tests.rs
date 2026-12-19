use super::classify;
use sdk::{Kind, Refusal};

#[test]
fn refusals_are_classified() {
    let throttled = classify(
        429,
        r#"{"__type":"com.amazon.kiro#ThrottlingException","message":"slow"}"#,
    );
    assert_eq!(throttled, Refusal::new(Kind::Overloaded, "slow"));
    let invalid = r#"{"__type":"com.amazon.kiro.runtimeservice#ValidationException","message":"Invalid model ID.","reason":"INVALID_MODEL_ID"}"#;
    assert_eq!(
        classify(400, invalid),
        Refusal::new(Kind::Provider, "HTTP 400: Invalid model ID.")
    );
    let denied = r#"{"__type":"com.amazon.aws.codewhisperer#AccessDeniedException","message":"The bearer token included in the request is invalid."}"#;
    assert_eq!(classify(403, denied).kind, Kind::Unauthorized);
    let long = r#"{"__type":"x#ValidationException","message":"Input is too long.","reason":"CONTENT_LENGTH_EXCEEDS_THRESHOLD"}"#;
    assert_eq!(classify(400, long).kind, Kind::TooLong);
}

#[test]
fn a_forbidden_answer_asks_to_sign_in_again_only_when_it_is_about_the_credential() {
    let stale = r#"{"message":"The security token included in the request is expired"}"#;
    assert_eq!(classify(403, stale).kind, Kind::Unauthorized);
    let expired = r#"{"__type":"com.amazon.coral.service#ExpiredTokenException","message":"old"}"#;
    assert_eq!(classify(403, expired).kind, Kind::Unauthorized);
    let place = r#"{"__type":"com.amazon.aws.codewhisperer#AccessDeniedException","message":"This feature is not available in your region."}"#;
    assert_eq!(
        classify(403, place),
        Refusal::new(
            Kind::Provider,
            "HTTP 403: This feature is not available in your region."
        )
    );
    assert_eq!(
        classify(403, "<html>Forbidden by policy</html>"),
        Refusal::new(Kind::Provider, "HTTP 403: <html>Forbidden by policy</html>")
    );
    assert_eq!(classify(403, "").kind, Kind::Unauthorized);
    assert_eq!(classify(401, "").kind, Kind::Unauthorized);
}

#[test]
fn a_spent_monthly_limit_is_not_tried_again_while_a_brief_limit_is() {
    let spent = r#"{"__type":"com.amazon.aws.codewhisperer#ThrottlingException","message":"You have reached the limit.","reason":"MONTHLY_REQUEST_COUNT"}"#;
    assert_eq!(
        classify(429, spent),
        Refusal::new(Kind::Provider, "HTTP 429: You have reached the limit.")
    );
    let brief = r#"{"__type":"com.amazon.aws.codewhisperer#ThrottlingException","message":"Too many requests","reason":"INSUFFICIENT_MODEL_CAPACITY"}"#;
    assert_eq!(classify(429, brief).kind, Kind::Overloaded);
}

#[test]
fn every_documented_spent_reason_is_the_providers_word() {
    let month = r#"{"__type":"ThrottlingException","message":"Maximum Request reached for this month.","reason":"MONTHLY_REQUEST_COUNT"}"#;
    assert_eq!(classify(429, month).kind, Kind::Provider);
    let day = r#"{"__type":"com.amazon.aws.codewhisperer#ThrottlingException","message":"Maximum Request reached for today.","reason":"DAILY_REQUEST_COUNT"}"#;
    assert_eq!(
        classify(429, day),
        Refusal::new(
            Kind::Provider,
            "HTTP 429: Maximum Request reached for today."
        )
    );
    let overage = r#"{"__type":"com.amazon.aws.codewhisperer#ServiceQuotaExceededException","message":"Overage limit reached.","reason":"OVERAGE_REQUEST_LIMIT_EXCEEDED"}"#;
    assert_eq!(classify(402, overage).kind, Kind::Provider);
    assert_eq!(classify(429, overage).kind, Kind::Provider);
}
