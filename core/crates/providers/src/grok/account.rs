use super::Grok;
use crate::jv::Jv;
use crate::support::limits::{instant, number, pick, titled, window};
use crate::support::with_accept_json;
use crate::wires::expect_object;
use json::Value;
use sdk::{Call, Config, Ctx, Plan, PlanLimits, Provider};

fn first<'a>(values: &[&'a Value]) -> &'a Value {
    values
        .iter()
        .find(|value| !matches!(value, Value::Null))
        .copied()
        .unwrap_or(&Value::Null)
}

fn used_of(value: &Value) -> Option<f64> {
    let config = match value.at("config") {
        Value::Null => value,
        found => found,
    };
    number(first(&[
        config.at("creditUsagePercent"),
        config.at("credit_usage_percent"),
    ]))
}

fn reset_of(value: &Value) -> Option<String> {
    let config = value.at("config");
    let period = first(&[
        config.at("currentPeriod"),
        value.at("currentPeriod"),
        config.at("current_period"),
    ]);
    instant(first(&[
        period.at("end"),
        period.at("endsAt"),
        period.at("end_at"),
    ]))
}

impl PlanLimits for Grok {
    fn limits(&self, ctx: &Ctx, config: &Config) -> Option<Call> {
        if config.keyed() {
            return None;
        }
        Some(Call {
            url: ctx.settings.get("usage_url").to_string(),
            headers: with_accept_json(self.headers(ctx, config)),
            body: None,
        })
    }

    fn windows(&self, _ctx: &Ctx, value: &Value, language: &str) -> Result<Plan, String> {
        expect_object(value, "Grok billing")?;
        let label = pick(language, "Credits", "Créditos", "Créditos");
        let found = used_of(value)
            .map(|used| window("credits", label, used, reset_of(value)))
            .into_iter()
            .collect();
        let tier = first(&[
            value.at("subscription_tier"),
            value.at("subscriptionTier"),
            value.at("config").at("subscription_tier"),
        ]);
        Ok(Plan {
            plan: titled(tier),
            windows: found,
        })
    }
}

#[cfg(test)]
mod tests;
