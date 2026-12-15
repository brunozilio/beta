use super::{credential, denied, forbidden, resets, spent, wait};
use crate::ai_providers::jv::parse;
use json::Value;
use sdk::Kind;

fn value(text: &str) -> Value {
    parse(text).unwrap_or(Value::Null)
}

#[test]
fn only_a_refusal_about_the_credential_asks_to_sign_in_again() {
    for said in [
        "The bearer token included in the request is invalid.",
        "The security token included in the request is expired",
        "OAuth token has been revoked",
        "Incorrect API key provided",
        "Your session has expired",
        "Your authentication token has been invalidated",
        "UNAUTHENTICATED",
        "Invalid Authentication",
        "Request had invalid authentication credentials.",
        "Provided authentication token is expired.",
        "Sign in again with a passkey or SSO, then reconnect the app and retry.",
        "Please log in again",
    ] {
        assert!(credential(said), "{said}");
        assert_eq!(forbidden(said), Kind::Unauthorized, "{said}");
    }
}

#[test]
fn a_refusal_about_region_billing_permission_model_or_policy_is_the_providers_word() {
    for said in [
        "Country, region, or territory not supported",
        "Your credit balance is too low to access the API",
        "Your subscription has expired",
        "Your API key does not have permission to use the specified resource",
        "OAuth token does not meet scope requirement user:profile",
        "Project does not have access to model gpt-5.6",
        "Your organization must be verified to use this model",
        "Access to this model is disabled by your organization's policy",
        "<html><body>Access denied</body></html>",
        "OAuth authentication is currently not allowed for this organization.",
        "Request had insufficient authentication scopes.",
        "Validation required to continue.",
        "Cloud Code Private API has not been used in project 123 before or it is disabled.",
        "Your workspace inference hook blocked this request.",
        "User is not authorized to make this call.",
        "unauthorized: not licensed to use Copilot",
        "unauthorized: not authorized to use this Copilot feature",
    ] {
        assert!(!credential(said), "{said}");
        assert_eq!(forbidden(said), Kind::Provider, "{said}");
    }
}

#[test]
fn a_forbidden_answer_that_says_nothing_still_asks_to_sign_in_again() {
    assert_eq!(forbidden(" "), Kind::Unauthorized);
    assert_eq!(denied(401, "anything"), Some(Kind::Unauthorized));
    assert_eq!(denied(403, "region not supported"), Some(Kind::Provider));
    assert_eq!(denied(429, "token expired"), None);
}

#[test]
fn a_wait_is_said_in_days_hours_and_minutes() {
    assert_eq!(wait(1), "1 min");
    assert_eq!(wait(3600), "1 h");
    assert_eq!(wait(11_530), "3 h 13 min");
    assert_eq!(wait(90_000), "1 d 1 h");
}

#[test]
fn a_spent_limit_says_when_it_resets_if_the_body_does() {
    let within = value(r#"{"resets_in_seconds":11520}"#);
    assert_eq!(resets(&within).as_deref(), Some("it resets in 3 h 12 min"));
    let at = value(r#"{"resets_at":1797283800}"#);
    assert_eq!(
        spent("The usage limit has been reached.", &at),
        "The usage limit has been reached; it resets at 2026-12-14T21:30:00Z"
    );
    assert_eq!(resets(&value(r#"{"resets_at":"soon"}"#)), None);
    assert_eq!(spent("No quota.", &value("{}")), "No quota");
}
