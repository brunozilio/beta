use super::Copilot;
use super::auth::user_headers;
use builtin::ai_providers::jv::Jv;
use builtin::ai_providers::support::limits::{instant, monthly, number, pick, titled, window};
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
        builtin::ai_providers::wires::expect_object(value, "the Copilot user")?;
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
mod tests;
