use super::classify;
use sdk::{Kind, Refusal};

fn refused(code: u16, status: &str, message: &str, details: &str) -> String {
    format!(
        r#"{{"error":{{"code":{code},"status":"{status}","message":"{message}","details":[{details}]}}}}"#
    )
}

#[test]
fn a_forbidden_answer_asks_to_sign_in_again_only_when_it_is_about_the_credential() {
    let stale = refused(
        401,
        "UNAUTHENTICATED",
        "Request had invalid authentication credentials.",
        "",
    );
    assert_eq!(classify(401, &stale).kind, Kind::Unauthorized);
    let place = refused(
        403,
        "PERMISSION_DENIED",
        "User location is not supported for the API use.",
        "",
    );
    assert_eq!(
        classify(403, &place),
        Refusal::new(
            Kind::Provider,
            "User location is not supported for the API use."
        )
    );
    let project = refused(
        403,
        "PERMISSION_DENIED",
        "Permission denied on resource project example-project.",
        "",
    );
    assert_eq!(classify(403, &project).kind, Kind::Provider);
    assert_eq!(classify(403, "").kind, Kind::Unauthorized);
}

#[test]
fn a_spent_quota_is_not_tried_again_while_a_brief_limit_is() {
    let spent = refused(
        429,
        "RESOURCE_EXHAUSTED",
        "You have exhausted your capacity on this model. Your quota will reset after 3h20m10s.",
        r#"{"@type":"type.googleapis.com/google.rpc.ErrorInfo","reason":"QUOTA_EXHAUSTED"}"#,
    );
    assert_eq!(
        classify(429, &spent),
        Refusal::new(
            Kind::Provider,
            "You have exhausted your capacity on this model. Your quota will reset after 3h20m10s."
        )
    );
    let brief = refused(
        429,
        "RESOURCE_EXHAUSTED",
        "Resource has been exhausted (e.g. check quota).",
        r#"{"@type":"type.googleapis.com/google.rpc.ErrorInfo","reason":"RATE_LIMIT_EXCEEDED"}"#,
    );
    assert_eq!(classify(429, &brief).kind, Kind::Overloaded);
}

#[test]
fn spent_credits_and_a_spent_daily_quota_are_not_tried_again() {
    let credits = refused(
        429,
        "RESOURCE_EXHAUSTED",
        "Resource has been exhausted (e.g. check quota).",
        r#"{"@type":"type.googleapis.com/google.rpc.ErrorInfo","reason":"INSUFFICIENT_G1_CREDITS_BALANCE"}"#,
    );
    assert_eq!(classify(429, &credits).kind, Kind::Provider);
    let daily = refused(
        429,
        "RESOURCE_EXHAUSTED",
        "Quota exceeded",
        r#"{"@type":"type.googleapis.com/google.rpc.QuotaFailure","violations":[{"quotaId":"GenerateRequestsPerDayPerProjectPerModel-FreeTier"}]},{"@type":"type.googleapis.com/google.rpc.RetryInfo","retryDelay":"10s"}"#,
    );
    assert_eq!(classify(429, &daily).kind, Kind::Provider);
    let minute = refused(
        429,
        "RESOURCE_EXHAUSTED",
        "Quota exceeded",
        r#"{"@type":"type.googleapis.com/google.rpc.QuotaFailure","violations":[{"quotaId":"GenerateRequestsPerMinutePerProjectPerModel-FreeTier"}]}"#,
    );
    assert_eq!(classify(429, &minute).kind, Kind::Overloaded);
    let busy = refused(
        503,
        "UNAVAILABLE",
        "No capacity available for model",
        r#"{"@type":"type.googleapis.com/google.rpc.ErrorInfo","reason":"MODEL_CAPACITY_EXHAUSTED"}"#,
    );
    assert_eq!(classify(503, &busy).kind, Kind::Overloaded);
}
