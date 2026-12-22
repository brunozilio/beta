use super::Copilot;
use super::auth::user_headers;
use crate::jv::Jv;
use crate::support::limits::{instant, monthly, number, pick, titled, window};
use json::Value;
use sdk::{Call, Config, Ctx, Plan, PlanLimits};

const QUOTAS: [(&str, [&str; 6]); 3] = [
    (
        "premium_interactions",
        [
            "Premium requests",
            "Solicitudes premium",
            "Requisições premium",
            "Requêtes premium",
            "Premium-Anfragen",
            "Richieste premium",
        ],
    ),
    ("chat", ["Chat"; 6]),
    (
        "completions",
        [
            "Completions",
            "Autocompletado",
            "Autocompletar",
            "Complétions",
            "Vervollständigungen",
            "Completamenti",
        ],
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
        crate::wires::expect_object(value, "the Copilot user")?;
        let resets = instant(value.at("quota_reset_date_utc"))
            .or_else(|| instant(value.at("quota_reset_date")));
        let mut found = Vec::new();
        for (id, said) in QUOTAS {
            let entry = value.at("quota_snapshots").at(id);
            let Some(remaining) = number(entry.at("percent_remaining")) else {
                continue;
            };
            if entry.at("unlimited") == &Value::Bool(true) {
                continue;
            }
            found.push(monthly(window(
                id,
                pick(language, said),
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
