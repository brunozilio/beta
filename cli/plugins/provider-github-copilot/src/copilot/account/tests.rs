use crate::copilot::Copilot;
use builtin::ai_providers::support::host::{Env, FakeHost};
use json::Value;
use sdk::{PlanLimits, Provider};

#[test]
fn limited_quotas_are_used_percent_and_unlimited_ones_are_skipped() {
    let value = json::parse(r#"{"copilot_plan":"individual_pro","quota_reset_date":"2026-12-01","quota_snapshots":{"premium_interactions":{"entitlement":300,"percent_remaining":62.5,"unlimited":false},"chat":{"entitlement":0,"percent_remaining":100,"unlimited":true},"completions":{"percent_remaining":100.0,"unlimited":false}}}"#).unwrap_or(Value::Null);
    let env = Env::new(Copilot.settings(), FakeHost::default());
    let usage = Copilot
        .windows(&env.ctx(), &value, "pt-BR")
        .unwrap_or_default();
    assert_eq!(usage.plan.as_deref(), Some("Individual pro"));
    let shown: Vec<_> = usage
        .windows
        .iter()
        .map(|w| {
            (
                w.id.as_str(),
                w.label.as_str(),
                w.used_percent,
                w.resets_at.as_deref(),
            )
        })
        .collect();
    let reset = Some("2026-12-01T00:00:00Z");
    assert_eq!(
        shown,
        vec![
            ("premium_interactions", "Requisições premium", 37.5, reset),
            ("completions", "Autocompletar", 0.0, reset)
        ]
    );
    assert_eq!(
        usage.windows[0].starts_at.as_deref(),
        Some("2026-11-01T00:00:00Z")
    );
    let none = json::parse(
        r#"{"quota_reset_date_utc":"2026-12-01T00:00:00.000Z","quota_reset_date":"2026-11-30"}"#,
    )
    .unwrap_or(Value::Null);
    let empty = Copilot
        .windows(&env.ctx(), &none, "pt-BR")
        .unwrap_or_default();
    assert!(empty.windows.is_empty() && empty.plan.is_none());
    assert!(
        Copilot
            .windows(&env.ctx(), &Value::String("x".to_string()), "pt-BR")
            .is_err()
    );
}
