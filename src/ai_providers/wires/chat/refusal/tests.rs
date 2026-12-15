use super::classify;
use sdk::{Kind, Refusal};

#[test]
fn statuses_say_what_kind_of_failure_it_was() {
    assert_eq!(classify(401, "{}").kind, Kind::Unauthorized);
    assert_eq!(classify(403, "").kind, Kind::Unauthorized);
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

#[test]
fn a_forbidden_answer_asks_to_sign_in_again_only_when_it_is_about_the_credential() {
    let stale = r#"{"error":{"message":"Your access token has expired"}}"#;
    assert_eq!(
        classify(403, stale),
        Refusal::new(Kind::Unauthorized, "Your access token has expired")
    );
    let place = r#"{"error":{"message":"Country, region, or territory not supported","code":"unsupported_country_region_territory"}}"#;
    assert_eq!(
        classify(403, place),
        Refusal::new(
            Kind::Provider,
            "Country, region, or territory not supported"
        )
    );
    let model = r#"{"error":{"message":"Project does not have access to model gpt-5.6"}}"#;
    assert_eq!(classify(403, model).kind, Kind::Provider);
    assert_eq!(classify(403, "Access denied").kind, Kind::Provider);
}

#[test]
fn a_spent_quota_is_not_tried_again_while_a_brief_limit_is() {
    let spent = r#"{"error":{"message":"You exceeded your current quota, please check your plan and billing details.","type":"insufficient_quota","code":"insufficient_quota"}}"#;
    assert_eq!(classify(429, spent).kind, Kind::Provider);
    for code in [
        "billing_not_active",
        "credit_balance_exhausted",
        "api_key_spend_limit_exceeded",
        "project_spend_limit_exceeded",
        "organization_spend_limit_exceeded",
        "organization_usage_limit_exceeded",
    ] {
        let body = format!(r#"{{"error":{{"message":"No more.","code":"{code}"}}}}"#);
        assert_eq!(classify(429, &body).kind, Kind::Provider, "{code}");
    }
    let brief =
        r#"{"error":{"message":"Rate limit reached for requests","code":"rate_limit_exceeded"}}"#;
    assert_eq!(classify(429, brief).kind, Kind::Overloaded);
}
