use crate::antigravity::Antigravity;
use crate::antigravity::testing::{env, signed_in};
use builtin::ai_providers::support::host::keyed;
use json::Value;
use sdk::PlanLimits;

#[test]
fn each_bucket_reports_the_share_of_its_quota_already_used() {
    let value = json::parse(
        r#"{"groups":[{"buckets":[{"bucketId":"gemini-pro","displayName":"Gemini Pro","quotaInfo":{"remainingFraction":0.75,"resetTime":"2026-11-29T00:00:00Z"}},{"bucketId":"unmetered","quotaInfo":{}}]}]}"#,
    )
    .unwrap_or(Value::Null);
    let usage = Antigravity
        .windows(&env().ctx(), &value, "pt-BR")
        .unwrap_or_default();
    assert_eq!(usage.windows.len(), 1);
    let first = &usage.windows[0];
    assert_eq!(
        (first.label.as_str(), first.used_percent),
        ("Gemini Pro", 25.0)
    );
    assert_eq!(first.resets_at.as_deref(), Some("2026-11-29T00:00:00Z"));
    assert!(
        Antigravity
            .windows(&env().ctx(), &Value::Array(Vec::new()), "pt-BR")
            .is_err()
    );
    let call = Antigravity
        .limits(&env().ctx(), &signed_in())
        .unwrap_or_else(|| panic!("no call"));
    assert!(call.url.ends_with("/v1internal:retrieveUserQuotaSummary"));
    assert!(Antigravity.limits(&env().ctx(), &keyed("AIza-1")).is_none());
}
