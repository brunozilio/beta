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
    assert_eq!(
        classify(
            429,
            r#"{"error":{"code":"rate_limit_exceeded","message":"slow"}}"#
        ),
        Refusal::new(Kind::Overloaded, "slow")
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

#[test]
fn a_spent_plan_limit_is_not_tried_again_and_says_when_it_resets() {
    let limit = r#"{"error":{"type":"usage_limit_reached","message":"The usage limit has been reached","plan_type":"plus","resets_in_seconds":11520}}"#;
    assert_eq!(
        classify(429, limit),
        Refusal::new(
            Kind::Provider,
            "The usage limit has been reached; it resets in 3 h 12 min"
        )
    );
    let silent =
        r#"{"error":{"type":"usage_limit_reached","message":"The usage limit has been reached"}}"#;
    assert_eq!(
        classify(429, silent),
        Refusal::new(Kind::Provider, "The usage limit has been reached")
    );
    let quota =
        r#"{"error":{"code":"insufficient_quota","message":"You exceeded your current quota."}}"#;
    assert_eq!(classify(429, quota).kind, Kind::Provider);
    let failed = r#"{"type":"response.failed","response":{"error":{"code":"usage_limit_reached","message":"The usage limit has been reached","resets_at":1797283800}}}"#;
    assert_eq!(
        run(Wire::Responses, &datas(&[failed])).error,
        Some(Refusal::new(
            Kind::Provider,
            "The usage limit has been reached; it resets at 2026-12-14T21:30:00Z"
        ))
    );
}

#[test]
fn every_documented_spent_code_is_the_providers_word_whichever_field_names_it() {
    let capped = r#"{"error":{"type":"usage_limit_reached","code":"spend_limit_reached","message":"You've reached your spend limit. Contact your administrator for more access.","resets_at":1797283800}}"#;
    assert_eq!(
        classify(429, capped),
        Refusal::new(
            Kind::Provider,
            "You've reached your spend limit. Contact your administrator for more access; it resets at 2026-12-14T21:30:00Z"
        )
    );
    for code in [
        "usage_not_included",
        "usage_limit_exceeded",
        "billing_not_active",
        "credit_balance_exhausted",
        "api_key_spend_limit_exceeded",
        "project_spend_limit_exceeded",
        "organization_spend_limit_exceeded",
        "organization_usage_limit_exceeded",
    ] {
        let body = format!(r#"{{"error":{{"code":"{code}","message":"No more."}}}}"#);
        assert_eq!(classify(429, &body).kind, Kind::Provider, "{code}");
        let event = format!(
            r#"{{"type":"response.failed","response":{{"error":{{"code":"{code}","message":"No more."}}}}}}"#
        );
        let failed = run(Wire::Responses, &datas(&[&event])).error;
        assert_eq!(
            failed.map(|found| found.kind),
            Some(Kind::Provider),
            "{code}"
        );
    }
    let brief = r#"{"error":{"type":"rate_limit_error","code":"slow_down","message":"Slow down"}}"#;
    assert_eq!(classify(429, brief).kind, Kind::Overloaded);
}

#[test]
fn a_forbidden_answer_asks_to_sign_in_again_only_when_it_is_about_the_credential() {
    let stale = r#"{"error":{"code":"token_expired","message":"Provided authentication token is expired."}}"#;
    assert_eq!(classify(403, stale).kind, Kind::Unauthorized);
    let place = r#"{"error":{"code":"unsupported_country_region_territory","message":"Country, region, or territory not supported"}}"#;
    assert_eq!(
        classify(403, place),
        Refusal::new(
            Kind::Provider,
            "Country, region, or territory not supported"
        )
    );
    let policy = r#"{"detail":"Your organization has disabled this model"}"#;
    assert_eq!(classify(403, policy), Refusal::new(Kind::Provider, policy));
    assert_eq!(
        classify(
            403,
            r#"{"detail":"Could not validate your token: it is expired"}"#
        )
        .kind,
        Kind::Unauthorized
    );
    assert_eq!(classify(403, "").kind, Kind::Unauthorized);
    let stronger = r#"{"error":{"code":"daybreak_red_strong_session_required","message":"This request was rejected."}}"#;
    assert_eq!(
        classify(403, stronger),
        Refusal::new(Kind::Unauthorized, "This request was rejected.")
    );
}
