use crate::ai_providers::wires::Wire;
use crate::ai_providers::wires::messages::classify;
use crate::ai_providers::wires::testing::{datas, run};
use sdk::Kind;

#[test]
fn error_events_say_what_kind_of_failure_it_was() {
    let kind = |kind: &str, message: &str| {
        let event =
            format!(r#"{{"type":"error","error":{{"type":"{kind}","message":"{message}"}}}}"#);
        run(Wire::Messages, &datas(&[&event])).error.map(|e| e.kind)
    };
    assert_eq!(kind("overloaded_error", "busy"), Some(Kind::Overloaded));
    assert_eq!(
        kind("authentication_error", "bad key"),
        Some(Kind::Unauthorized)
    );
    assert_eq!(
        kind("invalid_request_error", "prompt is too long"),
        Some(Kind::TooLong)
    );
    assert_eq!(
        kind("invalid_request_error", "bad field"),
        Some(Kind::Provider)
    );
}

#[test]
fn refusals_name_their_kind() {
    let refused = |kind: &str, message: &str| {
        format!(r#"{{"type":"error","error":{{"type":"{kind}","message":"{message}"}}}}"#)
    };
    let found = classify(529, &refused("overloaded_error", "Overloaded"));
    assert_eq!(
        (found.kind, found.message.as_str()),
        (Kind::Overloaded, "Overloaded")
    );
    assert_eq!(
        classify(401, &refused("authentication_error", "invalid x-api-key")).kind,
        Kind::Unauthorized
    );
    assert_eq!(
        classify(413, "big"),
        sdk::Refusal::new(Kind::TooLong, "big")
    );
    assert_eq!(
        classify(503, "down"),
        sdk::Refusal::new(Kind::Overloaded, "HTTP 503")
    );
    assert_eq!(
        classify(400, "nope"),
        sdk::Refusal::new(Kind::Provider, "HTTP 400: nope")
    );
}

#[test]
fn a_forbidden_answer_asks_to_sign_in_again_only_when_it_is_about_the_credential() {
    let refused = |kind: &str, message: &str| {
        format!(r#"{{"type":"error","error":{{"type":"{kind}","message":"{message}"}}}}"#)
    };
    let revoked = refused("permission_error", "OAuth token has been revoked");
    assert_eq!(classify(403, &revoked).kind, Kind::Unauthorized);
    let key = "Your API key does not have permission to use the specified resource";
    assert_eq!(
        classify(403, &refused("permission_error", key)),
        sdk::Refusal::new(Kind::Provider, key)
    );
    let place = "Request not allowed";
    assert_eq!(
        classify(403, &refused("forbidden", place)).kind,
        Kind::Provider
    );
    assert_eq!(
        classify(403, "<html>Access denied in your region</html>").kind,
        Kind::Provider
    );
    assert_eq!(classify(403, "").kind, Kind::Unauthorized);
}

#[test]
fn a_reached_spend_cap_is_not_tried_again_while_a_rate_or_ramp_limit_is() {
    let said = "You have reached your API usage limits: your organization has crossed its monthly API usage threshold, set based on your organization's API tier. You will regain access on 2026-09-01 at 00:00 UTC.";
    let capped = format!(
        r#"{{"type":"error","error":{{"type":"rate_limit_error","message":"{said}","details":{{"error_code":"enforced_spend_limit_reached"}}}},"request_id":"req_018EeWyXxfu5pfWkrYcMdjWG"}}"#
    );
    assert_eq!(
        classify(429, &capped),
        sdk::Refusal::new(Kind::Provider, said)
    );
    let ramp = r#"{"type":"error","error":{"type":"rate_limit_error","message":"Usage grew too fast.","details":{"error_code":"ramp_limit_exceeded"}}}"#;
    assert_eq!(classify(429, ramp).kind, Kind::Overloaded);
    let rate = r#"{"type":"error","error":{"type":"rate_limit_error","message":"This request would exceed the rate limit for your organization."}}"#;
    assert_eq!(classify(429, rate).kind, Kind::Overloaded);
}
