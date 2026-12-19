use crate::grok::Grok;
use crate::grok::testing::signed_in;
use builtin::ai_providers::support::host::{Env, FakeHost, header, keyed};
use json::Value;
use sdk::{PlanLimits, Provider};

#[test]
fn the_credit_share_used_and_the_plan_are_read_from_the_billing_answer() {
    let env = Env::new(Grok.settings(), FakeHost::default());
    let value = json::parse(
        r#"{"config":{"creditUsagePercent":37.5,"currentPeriod":{"end":"2026-12-01T00:00:00Z"}},"subscription_tier":"SuperGrok"}"#,
    )
    .unwrap_or(Value::Null);
    let usage = Grok
        .windows(&env.ctx(), &value, "pt-BR")
        .unwrap_or_default();
    assert_eq!(usage.plan.as_deref(), Some("SuperGrok"));
    assert_eq!(usage.windows.len(), 1);
    let credits = &usage.windows[0];
    assert_eq!(credits.label, "Créditos");
    assert_eq!(credits.used_percent, 37.5);
    assert_eq!(credits.resets_at.as_deref(), Some("2026-12-01T00:00:00Z"));
    assert!(Grok.windows(&env.ctx(), &Value::Null, "en").is_err());
    let bare = json::parse(r#"{"credit_usage_percent":5}"#).unwrap_or(Value::Null);
    let usage = Grok.windows(&env.ctx(), &bare, "en").unwrap_or_default();
    assert_eq!(usage.windows[0].label, "Credits");
}

#[test]
fn the_billing_call_is_a_json_get_and_an_api_key_has_no_plan_credits() {
    let env = Env::new(Grok.settings(), FakeHost::default());
    let call = Grok
        .limits(&env.ctx(), &signed_in())
        .unwrap_or_else(|| panic!("no call"));
    assert_eq!(
        call.url,
        "https://cli-chat-proxy.grok.com/v1/billing?format=credits"
    );
    assert_eq!(header(&call.headers, "authorization"), Some("Bearer a"));
    assert_eq!(header(&call.headers, "accept"), Some("application/json"));
    assert_eq!(
        call.headers.iter().filter(|(n, _)| n == "accept").count(),
        1
    );
    let config = keyed(" xai-1 ");
    assert_eq!(
        header(&Grok.headers(&env.ctx(), &config), "authorization"),
        Some("Bearer xai-1")
    );
    assert!(Grok.limits(&env.ctx(), &config).is_none());
}
