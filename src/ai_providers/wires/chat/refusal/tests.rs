use super::classify;
use sdk::{Kind, Refusal};

#[test]
fn statuses_say_what_kind_of_failure_it_was() {
    assert_eq!(classify(401, "{}").kind, Kind::Unauthorized);
    assert_eq!(classify(403, "no").kind, Kind::Unauthorized);
    assert_eq!(classify(413, "big").kind, Kind::TooLong);
    let long = r#"{"error":{"message":"This model's maximum context length is 8192 tokens"}}"#;
    assert_eq!(classify(400, long).kind, Kind::TooLong);
    let exceeded = classify(400, r#"{"error":{"message":"context length exceeded"}}"#);
    assert_eq!(
        exceeded,
        Refusal::new(Kind::TooLong, "context length exceeded")
    );
    assert_eq!(classify(502, "starting").kind, Kind::Overloaded);
    assert_eq!(classify(429, "slow down").kind, Kind::Overloaded);
    let unknown = classify(400, r#"{"error":{"message":"unknown field"}}"#);
    assert_eq!(unknown, Refusal::new(Kind::Provider, "unknown field"));
}
