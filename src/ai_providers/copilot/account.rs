use super::Copilot;
use super::auth::user_headers;
use crate::ai_providers::jv::Jv;
use crate::ai_providers::support::limits::{instant, monthly, number, pick, titled, window};
use json::Value;
use sdk::{Call, Config, Ctx, Plan, PlanLimits};

const QUOTAS: [(&str, [&str; 3]); 3] = [
    (
        "premium_interactions",
        [
            "Premium requests",
            "Solicitudes premium",
            "Requisições premium",
        ],
    ),
    ("chat", ["Chat", "Chat", "Chat"]),
    (
        "completions",
        ["Completions", "Autocompletado", "Autocompletar"],
    ),
];

impl PlanLimits for Copilot {
    fn limits(&self, ctx: &Ctx, config: &Config) -> Option<Call> {
        let headers = user_headers(ctx, config.access_token());
        Some(Call {
            url: ctx.settings.get("user_url").to_string(),
            headers,
            body: None,
        })
    }

    fn windows(&self, _ctx: &Ctx, value: &Value, language: &str) -> Result<Plan, String> {
        crate::ai_providers::wires::expect_object(value, "the Copilot user")?;
        let resets = instant(value.at("quota_reset_date_utc"))
            .or_else(|| instant(value.at("quota_reset_date")));
        let mut found = Vec::new();
        for (id, [en, es, pt]) in QUOTAS {
            let entry = value.at("quota_snapshots").at(id);
            let Some(remaining) = number(entry.at("percent_remaining")) else {
                continue;
            };
            if entry.at("unlimited") == &Value::Bool(true) {
                continue;
            }
            found.push(monthly(window(
                id,
                pick(language, en, es, pt),
                100.0 - remaining,
                resets.clone(),
            )));
        }
        Ok(Plan {
            plan: titled(value.at("copilot_plan")),
            windows: found,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::ai_providers::copilot::Copilot;
    use crate::ai_providers::support::host::{Env, FakeHost};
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
        let none = json::parse(r#"{"quota_reset_date_utc":"2026-12-01T00:00:00.000Z","quota_reset_date":"2026-11-30"}"#).unwrap_or(Value::Null);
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
}
