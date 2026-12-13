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
